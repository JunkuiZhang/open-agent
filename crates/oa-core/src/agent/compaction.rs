//! 上下文窗口管理。
//!
//! 负责：统计消息 token 数、判断是否需要压缩、
//! 对旧消息进行摘要或丢弃以保持在 token 限制内。

use crate::llm::token_counter::TokenCounter;
use crate::llm::types::ChatMessage;

/// 上下文压缩器
pub struct Compactor {
    /// Token 计数器
    counter: TokenCounter,
    /// 触发压缩的 token 阈值
    threshold: usize,
}

impl Compactor {
    /// 创建新的压缩器
    pub fn new(threshold: usize) -> Self {
        Self {
            counter: TokenCounter::default(),
            threshold,
        }
    }

    /// 统计消息列表的总 token 数
    pub fn count_tokens(&self, messages: &[ChatMessage]) -> usize {
        self.counter.count_messages(messages)
    }

    /// 检查是否需要压缩
    pub fn needs_compaction(&self, messages: &[ChatMessage]) -> bool {
        self.counter.count_messages(messages) >= self.threshold
    }

    /// 获取使用率（0.0 ~ 1.0+）
    pub fn usage_ratio(&self, messages: &[ChatMessage]) -> f64 {
        let tokens = self.counter.count_messages(messages) as f64;
        tokens / self.threshold as f64
    }

    /// 统计单条消息的 token 数
    pub fn count_message(&self, msg: &ChatMessage) -> usize {
        self.counter.count_message(msg)
    }
}

impl Default for Compactor {
    fn default() -> Self {
        Self::new(64_000)
    }
}
