//! System Prompt 构建器。
//!
//! 借鉴 cc-haha `resolveSystemPromptSections()` 的设计：
//! 并行解析所有注册的 section，按顺序拼接，在静态/动态边界插入标记。
//!
//! 使用方式：
//! ```ignore
//! let mut builder = SystemPromptBuilder::new();
//! builder.add(PromptSection::global_cached_sync("core", || core_prompt()));
//! builder.add(PromptSection::session_cached_sync("project", || project_ctx()));
//! builder.add(PromptSection::uncached("date", || Box::pin(async { today() })));
//! let prompt = builder.build().await;
//! ```

use std::sync::Mutex;
use tracing::{debug, info};

use super::section::{CacheStrategy, PROMPT_DYNAMIC_BOUNDARY, PromptSection};

/// System Prompt 构建器
///
/// 管理一组 PromptSection，支持并行解析和缓存。
/// 进程级全局缓存 sections 在所有 `SystemPromptBuilder` 实例间共享同一个静态缓存。
pub struct SystemPromptBuilder {
    sections: Vec<PromptSection>,
}

impl SystemPromptBuilder {
    /// 创建空的构建器
    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
        }
    }

    /// 添加一个 prompt section
    pub fn add(&mut self, section: PromptSection) -> &mut Self {
        self.sections.push(section);
        self
    }

    /// 获取 section 的数量
    pub fn len(&self) -> usize {
        self.sections.len()
    }

    /// 是否没有 section
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    /// 同步构建 system prompt（推荐，无死锁风险）。
    ///
    /// 按顺序解析所有 section，在有/无缓存策略的 section 之间插入
    /// `PROMPT_DYNAMIC_BOUNDARY` 标记。
    /// 所有 section 需通过 sync / session_cached_sync / global_cached_sync 创建。
    pub fn build_sync(&mut self) -> String {
        // 顺序解析所有 section（全为同步计算，无需并行）
        let results: Vec<(&str, String)> = self
            .sections
            .iter()
            .map(|section| {
                let name = section.name;
                let content = section.resolve_sync();
                debug!("Prompt section [{name}] resolved ({} chars)", content.len());
                (name, content)
            })
            .collect();

        // 按顺序拼接，在静态/动态边界插入标记
        let mut prompt = String::new();
        let mut last_strategy: Option<CacheStrategy> = None;
        let mut boundary_needed = false;

        for (i, (_name, content)) in results.iter().enumerate() {
            if content.is_empty() {
                continue;
            }

            let current_strategy = self.sections[i].cache_strategy;

            // 在 GlobalCache → 非 GlobalCache 之间插入边界标记
            if let Some(prev) = last_strategy {
                if prev == CacheStrategy::GlobalCache
                    && current_strategy != CacheStrategy::GlobalCache
                    && !boundary_needed
                {
                    prompt.push_str(PROMPT_DYNAMIC_BOUNDARY);
                    boundary_needed = true;
                    info!("已插入 SYSTEM_PROMPT_DYNAMIC_BOUNDARY 标记");
                }
            }

            if prompt.is_empty() {
                prompt.push_str(content);
            } else if prompt.ends_with('\n') || content.starts_with('\n') {
                prompt.push_str(content);
            } else {
                prompt.push_str("\n\n");
                prompt.push_str(content);
            }

            last_strategy = Some(current_strategy);
        }

        prompt
    }

    /// 异步构建（保留兼容，推荐使用 build_sync）
    pub async fn build(&mut self) -> String {
        let futures: Vec<_> = self
            .sections
            .iter()
            .map(|section| {
                let name = section.name;
                async move {
                    let content = section.resolve().await;
                    debug!("Prompt section [{name}] resolved ({} chars)", content.len());
                    (name, content)
                }
            })
            .collect();

        let results: Vec<(&str, String)> = futures_util::future::join_all(futures).await;

        let mut prompt = String::new();
        let mut last_strategy: Option<CacheStrategy> = None;
        let mut boundary_needed = false;

        for (i, (_name, content)) in results.iter().enumerate() {
            if content.is_empty() {
                continue;
            }
            let current_strategy = self.sections[i].cache_strategy;
            if let Some(prev) = last_strategy {
                if prev == CacheStrategy::GlobalCache
                    && current_strategy != CacheStrategy::GlobalCache
                    && !boundary_needed
                {
                    prompt.push_str(PROMPT_DYNAMIC_BOUNDARY);
                    boundary_needed = true;
                    info!("已插入 SYSTEM_PROMPT_DYNAMIC_BOUNDARY 标记");
                }
            }
            if prompt.is_empty() {
                prompt.push_str(content);
            } else if prompt.ends_with('\n') || content.starts_with('\n') {
                prompt.push_str(content);
            } else {
                prompt.push_str("\n\n");
                prompt.push_str(content);
            }
            last_strategy = Some(current_strategy);
        }

        prompt
    }

    /// 清除所有会话级缓存（GlobalCache 保留）。
    /// 在 /clear 或切换会话时调用。
    pub fn clear_session_cache(&self) {
        for section in &self.sections {
            section.clear_session_cache();
        }
        info!("已清除所有 session-cached prompt sections");
    }
}

impl Default for SystemPromptBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// 全局应用的 SystemPromptBuilder（带进程级 GlobalCache 共享）。
///
/// GlobalCache sections 在第一次 build() 后不再重新计算，
/// 即使创建新的 builder 实例也不会重新计算（因为缓存存储在 section 内部）。
pub struct GlobalPromptBuilder {
    inner: Mutex<SystemPromptBuilder>,
}

impl GlobalPromptBuilder {
    pub fn new(builder: SystemPromptBuilder) -> Self {
        Self {
            inner: Mutex::new(builder),
        }
    }

    pub fn build_sync(&self) -> String {
        self.inner.lock().unwrap().build_sync()
    }

    pub async fn build(&self) -> String {
        self.inner.lock().unwrap().build().await
    }

    pub fn clear_session_cache(&self) {
        self.inner.lock().unwrap().clear_session_cache();
    }
}
