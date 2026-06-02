//! 多层次上下文压缩系统。
//!
//! 借鉴 cc-haha 的分层压缩架构：snip → micro → auto → reactive，
//! 每个 layer 针对不同问题，按优先级排序依次尝试。
//!
//! # Layers
//!
//! 1. **SnipLayer** (0) — 截断过大的工具结果，基于 `max_result_size_chars`
//! 2. **MicroCompactLayer** (1) — 对单个超限工具结果做摘要压缩
//! 3. **AutoCompactLayer** (2) — LLM 摘要压缩（当上下文接近窗口限制时）
//! 4. **ReactiveCompactLayer** (3) — 收到 413 PromptTooLong 时按需压缩

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::llm::client::LlmClient;
use crate::llm::types::ChatMessage;

/// 压缩上下文信息
#[derive(Debug, Clone)]
pub struct CompactionContext {
    /// 当前 token 总数
    pub current_tokens: usize,
    /// 上下文窗口大小
    pub window_size: usize,
    /// 保留的最近消息数
    pub keep_recent: usize,
}

impl CompactionContext {
    /// 是否达到阈值（默认 80%）
    pub fn is_near_limit(&self) -> bool {
        self.current_tokens > self.window_size * 80 / 100
    }

    /// 是否严重超标（95%）
    pub fn is_critical(&self) -> bool {
        self.current_tokens > self.window_size * 95 / 100
    }
}

/// 压缩结果
#[derive(Debug)]
pub struct CompactionResult {
    /// 操作描述
    pub description: String,
    /// 压缩后 token 数（估估值）
    pub new_tokens: usize,
    /// 是否执行了压缩
    pub did_compact: bool,
}

/// 熔断器 — 防止无限重试压缩
#[derive(Debug)]
pub struct CircuitBreaker {
    /// 连续失败次数
    failures: AtomicU32,
    /// 熔断阈值（连续 N 次失败后停止）
    threshold: u32,
}

impl CircuitBreaker {
    pub fn new(threshold: u32) -> Self {
        Self {
            failures: AtomicU32::new(0),
            threshold,
        }
    }

    /// 记录一次失败，返回是否已熔断
    pub fn record_failure(&self) -> bool {
        let count = self.failures.fetch_add(1, Ordering::Relaxed) + 1;
        count >= self.threshold
    }

    /// 重置计数器
    pub fn reset(&self) {
        self.failures.store(0, Ordering::Relaxed);
    }

    /// 是否已熔断
    pub fn is_open(&self) -> bool {
        self.failures.load(Ordering::Relaxed) >= self.threshold
    }
}

/// 压缩层 trait
///
/// 每个 layer 负责一种压缩策略。按 priority() 排序，数字越小越先执行。
/// 当某层返回 `did_compact: true` 后，后续层可能不再需要执行。
#[async_trait::async_trait]
pub trait CompactionLayer: Send + Sync + fmt::Debug {
    /// 层名称
    fn name(&self) -> &'static str;

    /// 优先级（数字越小越先执行）
    fn priority(&self) -> u8;

    /// 判断是否需要此层的压缩
    fn should_compact(&self, ctx: &CompactionContext) -> bool;

    /// 执行压缩，修改消息历史
    async fn compact(
        &self,
        messages: &mut Vec<ChatMessage>,
        ctx: &CompactionContext,
    ) -> CompactionResult;
}

/// Snip 压缩层 — 截断超过大小限制的工具结果
///
/// 在工具结果进入历史前就做截断，不等待 LLM 调用。
/// 这是最轻量的压缩策略，应该在所有其他层之前执行。
#[derive(Debug, Clone)]
pub struct SnipLayer {
    /// 默认截断字符数
    default_max_chars: usize,
}

impl SnipLayer {
    pub fn new(default_max_chars: usize) -> Self {
        Self { default_max_chars }
    }

    /// 截断工具结果（可直接在工具执行后调用）
    pub fn snip_result(content: &str, max_chars: usize) -> String {
        if content.len() <= max_chars {
            return content.to_string();
        }

        // 在字符边界截断
        let mut end = max_chars;
        while end > 0 && !content.is_char_boundary(end) {
            end -= 1;
        }

        let snipped = &content[..end];
        let omitted = content.len() - snipped.len();
        format!("{snipped}\n\n... [{omitted} 字符已截断，完整输出需 read_file 读取 ...]")
    }
}

#[async_trait::async_trait]
impl CompactionLayer for SnipLayer {
    fn name(&self) -> &'static str {
        "snip"
    }

    fn priority(&self) -> u8 {
        0
    }

    fn should_compact(&self, _ctx: &CompactionContext) -> bool {
        // 始终检查 — snip 不以 token 阈值为条件
        true
    }

    async fn compact(
        &self,
        messages: &mut Vec<ChatMessage>,
        _ctx: &CompactionContext,
    ) -> CompactionResult {
        let mut snipped_count = 0;
        let before_chars: usize = messages
            .iter()
            .map(|m| m.content.as_deref().map(|c| c.len()).unwrap_or(0))
            .sum();

        for msg in messages.iter_mut() {
            if msg.role != crate::llm::types::Role::Tool {
                continue;
            }
            if let Some(ref content) = msg.content {
                if content.len() > self.default_max_chars {
                    msg.content = Some(Self::snip_result(content, self.default_max_chars));
                    snipped_count += 1;
                }
            }
        }

        let after_chars: usize = messages
            .iter()
            .map(|m| m.content.as_deref().map(|c| c.len()).unwrap_or(0))
            .sum();

        CompactionResult {
            description: format!(
                "snip: 截断 {snipped_count} 个工具结果（{before_chars} → {after_chars} 字符）"
            ),
            new_tokens: after_chars / 4, // 粗估
            did_compact: snipped_count > 0,
        }
    }
}

/// 压缩管道 — 管理多个压缩层，按优先级排序执行
#[derive(Debug)]
pub struct CompactionPipeline {
    layers: Vec<Box<dyn CompactionLayer>>,
    breaker: CircuitBreaker,
}

impl CompactionPipeline {
    pub fn new(breaker_threshold: u32) -> Self {
        Self {
            layers: Vec::new(),
            breaker: CircuitBreaker::new(breaker_threshold),
        }
    }

    /// 添加压缩层
    pub fn add_layer(&mut self, layer: Box<dyn CompactionLayer>) {
        self.layers.push(layer);
        // 按优先级排序
        self.layers.sort_by_key(|l| l.priority());
    }

    /// 获取熔断器引用
    pub fn breaker(&self) -> &CircuitBreaker {
        &self.breaker
    }

    /// 执行所有需要的压缩层
    pub async fn compact(
        &self,
        messages: &mut Vec<ChatMessage>,
        ctx: &CompactionContext,
    ) -> Vec<CompactionResult> {
        let mut results = Vec::new();

        for layer in &self.layers {
            if self.breaker.is_open() {
                tracing::warn!("CompactionPipeline 熔断器已打开，跳过后续压缩层");
                break;
            }

            if layer.should_compact(ctx) {
                tracing::info!("执行压缩层：{}", layer.name());
                let result = layer.compact(messages, ctx).await;

                let compacted = result.did_compact;
                results.push(result);

                if compacted {
                    // 压缩后重新检查是否需要继续
                    // （简单实现：继续执行后续层，让各层自己判断）
                }
            }
        }

        results
    }
}
