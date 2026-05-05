//! 对话摘要。
//!
//! 从首条用户消息生成简短对话标题（不超过 30 字）。
//! 同时用于上下文窗口压缩时的消息摘要。

use super::message::Message;

/// 生成对话标题（基于首条用户消息）
///
/// 规则：
/// 1. 找到第一条用户消息
/// 2. 截取前 30 个字符作为标题
/// 3. 如果超过 30 字符，添加 "..."
pub fn generate_title(messages: &[Message]) -> String {
    let first_user = messages.iter().find(|m| matches!(m, Message::User { .. }));

    match first_user {
        Some(msg) => {
            let content = msg.content();
            let trimmed = content.trim();
            if trimmed.len() <= 30 {
                trimmed.to_string()
            } else {
                format!("{}...", &trimmed[..30.min(trimmed.len())])
            }
        }
        None => "新对话".to_string(),
    }
}

/// 生成消息列表的摘要文本（用于上下文压缩）
///
/// 对消息列表进行简要描述，包含每条消息的角色和内容前几个字。
pub fn summarize_messages(messages: &[Message]) -> String {
    if messages.is_empty() {
        return String::new();
    }

    let mut summary = String::new();
    summary.push_str(&format!("[以下为 {} 条历史消息的摘要：]\n", messages.len()));

    for (i, msg) in messages.iter().enumerate() {
        let role = msg.role();
        let content = msg.content();
        let preview: String = content.chars().take(50).collect();
        let suffix = if content.chars().count() > 50 {
            "..."
        } else {
            ""
        };

        summary.push_str(&format!("{i}. [{role}] {preview}{suffix}\n"));
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_title_short() {
        let msgs = vec![Message::user("你好")];
        let title = generate_title(&msgs);
        assert_eq!(title, "你好");
    }

    #[test]
    fn test_generate_title_long() {
        let long_text = "这是一个很长的消息，用来测试标题截断功能是否正常工作";
        let msgs = vec![Message::user(long_text)];
        let title = generate_title(&msgs);
        assert!(title.len() <= 33); // 30 + "..."
        assert!(title.ends_with("..."));
    }

    #[test]
    fn test_generate_title_empty() {
        let msgs: Vec<Message> = vec![];
        let title = generate_title(&msgs);
        assert_eq!(title, "新对话");
    }

    #[test]
    fn test_summarize_messages() {
        let msgs = vec![
            Message::user("帮我写一个 Rust 函数"),
            Message::assistant_text("好的，以下是一个示例函数..."),
        ];
        let summary = summarize_messages(&msgs);
        assert!(summary.contains("user"));
        assert!(summary.contains("assistant"));
    }
}
