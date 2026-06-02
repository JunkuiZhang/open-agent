//! 记忆相关性评分与预取。
//!
//! 借鉴 cc-haha `findRelevantMemories.ts` 的设计：
//! 使用 side-query（轻量 LLM 调用）从所有记忆中选出最相关的若干条，
//! 避免将不相关的记忆注入主对话上下文。
//!
//! 预取机制：在用户消息到达后立即异步启动相关性搜索，
//! 与主 LLM 调用并行，完成后将结果传回主循环。
//!
//! # TODO: 接入调用链
//!
//! 当前 MemoryRelevanceScorer 和 MemoryPrefetch 已实现但未接入实际调用链。
//! 实际运行时只有 memory/mod.rs 中的 build_memory_index 老化标记生效（纯本地，
//! 不调 LLM）。
//!
//! 要完成接入，需要：
//!
//! 1. **在 send_message (chat.rs) 中触发预取**
//!    - 用户消息到达后立即 `tokio::spawn(MemoryPrefetch::start(...))`
//!    - 将 prefetch handle 存入 AgentEngine 或通过 channel 回传
//!    - 预取与 system prompt 构建并行进行
//!
//! 2. **在 engine 的 think-act-observe 循环中注入结果**
//!    - 每次 iteration 检查 prefetch 是否 settled
//!    - settled 后将相关记忆全文以 ChatMessage::user 注入
//!    - 注入格式参考 cc-haha 的 `<system-reminder>` 附件
//!    - 注入后标记 consumed，避免重复
//!
//! 3. **侧查询使用轻量模型**
//!    - max_tokens: 256
//!    - temperature: 0.0
//!    - JSON schema 约束输出（需 API 支持 structured output）
//!    - 用现有的 LlmClient，不走主对话历史
//!
//! 4. **去重保护**
//!    - 已在当前 turn 注入的 → skip（track surfaced paths per turn）
//!    - 模型已通过 read_file 读过的 → skip（track via FileStateCache）
//!    - Session 累计超过 60KB → 停止预取
//!    - 单词查询 → 不触发
//!    - 单轮最多 5 条
//!
//! 5. **取消支持**
//!    - 用户 cancel 时通过 CancellationToken 取消正在进行的 side-query
//!    - 用 tokio::select! 同时等待 prefetch 和 cancel token

use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use tokio::sync::oneshot;

use super::{MemoryEntry, MemoryType};
use crate::llm::client::LlmClient;
use crate::llm::types::ChatMessage;

/// 相关性评分阈值：低于此分数的记忆不注入
const RELEVANCE_THRESHOLD: f32 = 0.3;

/// 最多注入的相关记忆条数
const MAX_RELEVANT_MEMORIES: usize = 5;

/// 记忆老化阈值（天数）：超过此天数的记忆标记为陈旧
const STALE_DAYS: i64 = 7;

/// 带相关性评分的记忆
#[derive(Debug, Clone)]
pub struct ScoredMemory {
    pub entry: MemoryEntry,
    pub relevance: f32,
    pub is_stale: bool,
}

/// 判断记忆是否老旧（超过 STALE_DAYS 天未更新）
pub fn memory_age(entry: &MemoryEntry) -> Option<i64> {
    let modified = entry.path.metadata().ok()?.modified().ok()?;
    let modified_dt: DateTime<Utc> = modified.into();
    let now = Utc::now();
    let days = (now - modified_dt).num_days();
    Some(days)
}

/// 生成老化提示文本
pub fn memory_freshness_text(entry: &MemoryEntry) -> Option<String> {
    let days = memory_age(entry)?;
    if days > STALE_DAYS {
        Some(format!(
            "⚠️ 此记忆已有 {days} 天未更新。记忆是时间点观察，\
             可能与当前状态不一致，请验证后再引用。"
        ))
    } else {
        None
    }
}

/// 选择器 system prompt — 用于让 LLM 从记忆中挑选最相关的
const SELECTOR_PROMPT: &str = r#"你是记忆相关性筛选助手。

选出与用户查询最相关的记忆（最多5条），每条返回 0.0-1.0 的相关性分数。

规则：
- 挑剔筛选 — 无明显相关性则返回空列表
- 忽略关于"最近使用的工具"或"之前做了什么"的记忆（那些已经自动追踪）
- 忽略重复/冗余的记忆 — 同主题只保留最有信息量的一条
- 分数 0.7+ 表示高度相关（直接回答用户问题所需）
- 分数 0.3-0.7 表示背景相关（了解用户偏好所需）
- 分数 <0.3 无需返回

输出格式（JSON）：
[{"name": "记忆文件名", "relevance": 0.85}, ...]"#;

/// 记忆相关性评分器
pub struct MemoryRelevanceScorer {
    llm_client: Arc<LlmClient>,
}

impl MemoryRelevanceScorer {
    pub fn new(llm_client: Arc<LlmClient>) -> Self {
        Self { llm_client }
    }

    /// 从记忆中选出与查询最相关的，按分数排序
    pub async fn find_relevant(
        &self,
        query: &str,
        memories: &[MemoryEntry],
        already_surfaced: &std::collections::HashSet<String>,
    ) -> Vec<ScoredMemory> {
        if memories.is_empty() {
            return Vec::new();
        }

        // 过滤已在本次对话中展示过的记忆
        let candidates: Vec<_> = memories
            .iter()
            .filter(|m| !already_surfaced.contains(&m.name))
            .collect();

        if candidates.is_empty() {
            return Vec::new();
        }

        // 构建记忆清单文本
        let memory_list: Vec<String> = candidates
            .iter()
            .map(|m| {
                format!(
                    "- [{}] ({}) {}",
                    m.name,
                    m.memory_type.as_str(),
                    m.description
                )
            })
            .collect();

        let prompt = format!(
            "用户查询：{query}\n\n可用记忆：\n{}\n\n选出最相关的（最多{MAX_RELEVANT_MEMORIES}条）：",
            memory_list.join("\n")
        );

        let messages = vec![
            ChatMessage::system(SELECTOR_PROMPT),
            ChatMessage::user(&prompt),
        ];

        // 轻量 LLM 调用（side-query，不影响主对话）
        let response = match self
            .llm_client
            .chat(&messages, None, Some(256), Some(0.0), None)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("记忆相关性搜索失败：{e}");
                return Vec::new();
            }
        };

        let text = response
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .unwrap_or_default();

        // 解析 JSON 结果
        parse_relevance_response(&text, &candidates)
    }
}

/// 解析 LLM 返回的相关性评分
fn parse_relevance_response(text: &str, candidates: &[&MemoryEntry]) -> Vec<ScoredMemory> {
    // 提取 JSON 数组
    let json_start = text.find('[');
    let json_end = text.rfind(']');

    let json_str = match (json_start, json_end) {
        (Some(s), Some(e)) if s < e => &text[s..=e],
        _ => return Vec::new(),
    };

    let scores: Vec<serde_json::Value> = match serde_json::from_str(json_str) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };

    let mut results = Vec::new();
    for item in scores {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let relevance = item
            .get("relevance")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;

        if relevance < RELEVANCE_THRESHOLD {
            continue;
        }

        if let Some(entry) = candidates.iter().find(|m| m.name == name) {
            let is_stale = memory_age(entry).unwrap_or(0) > STALE_DAYS;
            results.push(ScoredMemory {
                entry: (*entry).clone(),
                relevance,
                is_stale,
            });
        }
    }

    // 按分数降序排序，最多取 MAX_RELEVANT_MEMORIES 条
    results.sort_by(|a, b| b.relevance.partial_cmp(&a.relevance).unwrap());
    results.truncate(MAX_RELEVANT_MEMORIES);

    results
}

/// 预取结果通道
pub struct MemoryPrefetch {
    /// oneshot 接收端 — 当相关性搜索完成时返回结果
    rx: Option<oneshot::Receiver<Vec<ScoredMemory>>>,
}

impl MemoryPrefetch {
    /// 创建新的预取任务（异步启动 side-query）
    pub fn start(
        llm_client: Arc<LlmClient>,
        query: String,
        memories: Vec<MemoryEntry>,
        already_surfaced: std::collections::HashSet<String>,
    ) -> Self {
        let (tx, rx) = oneshot::channel();

        tokio::spawn(async move {
            let scorer = MemoryRelevanceScorer::new(llm_client);
            let results = scorer
                .find_relevant(&query, &memories, &already_surfaced)
                .await;
            let _ = tx.send(results);
        });

        Self { rx: Some(rx) }
    }

    /// 等待预取完成（非阻塞检查）
    pub async fn try_get(&mut self) -> Option<Vec<ScoredMemory>> {
        if let Some(rx) = self.rx.take() {
            match rx.await {
                Ok(results) => Some(results),
                Err(_) => None,
            }
        } else {
            None
        }
    }
}

/// 格式化相关记忆为注入文本
pub fn format_relevant_memories(scored: &[ScoredMemory]) -> String {
    if scored.is_empty() {
        return String::new();
    }

    let mut text = String::from("## 相关记忆\n\n以下是与当前任务相关的记忆（按相关度排序）：\n\n");
    for (i, sm) in scored.iter().enumerate() {
        let freshness = if sm.is_stale {
            memory_freshness_text(&sm.entry).unwrap_or_default()
        } else {
            String::new()
        };
        text.push_str(&format!(
            "### {}. {} (相关度: {:.0}%)\n{}\n",
            i + 1,
            sm.entry.description,
            sm.relevance * 100.0,
            sm.entry.body
        ));
        if !freshness.is_empty() {
            text.push_str(&format!("{freshness}\n"));
        }
        text.push('\n');
    }

    text
}
