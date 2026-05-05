//! Token 计数器。
//!
//! 使用 tiktoken-rs 统计消息的 token 数。
//! 用于上下文窗口管理和压缩判断。

use tracing::warn;

use super::types::ChatMessage;
use super::types::ToolDef;

/// Token 计数器，使用 cl100k_base 编码（GPT-4 / DeepSeek 通用）
pub struct TokenCounter {
    /// tiktoken 核心 BPE 实例
    bpe: tiktoken_rs::CoreBPE,
}

impl TokenCounter {
    /// 创建新的 Token 计数器（使用 cl100k_base 编码）
    pub fn new() -> Result<Self, String> {
        let bpe = tiktoken_rs::cl100k_base().map_err(|e| format!("加载 tiktoken 模型失败：{e}"))?;
        Ok(Self { bpe })
    }

    /// 统计字符串的 token 数
    pub fn count(&self, text: &str) -> usize {
        self.bpe.encode_with_special_tokens(text).len()
    }

    /// 统计单条消息的近似 token 数
    ///
    /// 计算方式：消息角色标记（~4 tokens）+ 内容 token 数 + 工具调用 token 数
    pub fn count_message(&self, msg: &ChatMessage) -> usize {
        let mut total = 4; // 角色标记的开销

        if let Some(ref content) = msg.content {
            total += self.count(content);
        }

        // 工具调用
        if let Some(ref tool_calls) = msg.tool_calls {
            for tc in tool_calls {
                total += self.count(&tc.function.name);
                total += self.count(&tc.function.arguments);
                total += 10; // JSON 结构开销的近似值
            }
        }

        // 工具调用 ID
        if let Some(ref id) = msg.tool_call_id {
            total += self.count(id);
        }

        total
    }

    /// 统计消息列表的总 token 数
    pub fn count_messages(&self, messages: &[ChatMessage]) -> usize {
        messages.iter().map(|m| self.count_message(m)).sum()
    }

    /// 估算工具定义的 token 开销
    ///
    /// 将 JSON Schema 序列化后统计 token 数。
    pub fn count_tool_defs(&self, tools: &[ToolDef]) -> usize {
        let mut total = 0;
        for tool in tools {
            if let Ok(json) = serde_json::to_string(tool) {
                total += self.count(&json);
            }
        }
        total
    }

    /// 估算单条消息如果替换为摘要文本后能节省的 token 数
    ///
    /// # 参数
    /// - `msg`: 被压缩的消息
    /// - `summary`: 压缩后的摘要文本
    pub fn estimate_savings(&self, msg: &ChatMessage, summary: &str) -> i64 {
        let original = self.count_message(msg) as i64;
        let compressed = self.count(summary) as i64 + 10; // 摘要消息的结构开销
        original - compressed
    }
}

impl Default for TokenCounter {
    fn default() -> Self {
        Self::new().unwrap_or_else(|e| {
            warn!("创建 TokenCounter 失败：{e}，使用空实现占位");
            // 注意：此路径仅在 tiktoken 模型文件不可用时发生
            // 实际使用中应确保模型文件可访问
            panic!("TokenCounter 初始化失败：{e}")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_count_english() {
        let counter = TokenCounter::new().expect("创建 TokenCounter 失败");
        let count = counter.count("Hello, world!");
        assert!(count > 0, "英文文本应有 token 计数");
    }

    #[test]
    fn test_count_chinese() {
        let counter = TokenCounter::new().expect("创建 TokenCounter 失败");
        let count = counter.count("你好世界");
        assert!(count > 0, "中文文本应有 token 计数");
    }

    #[test]
    fn test_count_message() {
        let counter = TokenCounter::new().expect("创建 TokenCounter 失败");
        let msg = ChatMessage::user("Hello, how are you?");
        let count = counter.count_message(&msg);
        assert!(count > 0, "消息应有 token 计数");
    }

    #[test]
    fn test_count_messages() {
        let counter = TokenCounter::new().expect("创建 TokenCounter 失败");
        let messages = vec![
            ChatMessage::system("You are a helpful assistant."),
            ChatMessage::user("Hi!"),
            ChatMessage::assistant("Hello! How can I help you?"),
        ];
        let total = counter.count_messages(&messages);
        let single = counter.count_message(&messages[0]);
        assert!(total > single, "多条消息的总 token 应大于单条");
    }
}
