//! 消息类型定义。
//!
//! 定义 Message 枚举（User、Assistant、Tool）
//! 和 Conversation 结构体（消息列表 + 元数据）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::llm::types::{ChatMessage, Role, ToolCall};

const MAX_FILE_CHANGE_CONTENT_BYTES: usize = 80_000;
const MAX_LINE_DELTA_CELLS: usize = 2_000_000;

/// Agent 实际应用的文件改动记录。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileChangeRecord {
    pub path: String,
    pub original: String,
    pub modified: String,
    #[serde(default)]
    pub original_truncated: bool,
    #[serde(default)]
    pub modified_truncated: bool,
    pub added_lines: u32,
    pub removed_lines: u32,
    pub tool_call_id: String,
    pub tool_name: String,
    pub timestamp: DateTime<Utc>,
}

impl FileChangeRecord {
    pub fn new(
        path: impl Into<String>,
        original: impl Into<String>,
        modified: impl Into<String>,
        tool_call_id: impl Into<String>,
        tool_name: impl Into<String>,
    ) -> Self {
        let original = original.into();
        let modified = modified.into();
        let (added_lines, removed_lines) = count_line_delta(&original, &modified);
        let (original, original_truncated) = truncate_file_change_content(original);
        let (modified, modified_truncated) = truncate_file_change_content(modified);
        Self {
            path: path.into(),
            original,
            modified,
            original_truncated,
            modified_truncated,
            added_lines,
            removed_lines,
            tool_call_id: tool_call_id.into(),
            tool_name: tool_name.into(),
            timestamp: Utc::now(),
        }
    }
}

fn count_line_delta(original: &str, modified: &str) -> (u32, u32) {
    let original_lines: Vec<&str> = original.lines().collect();
    let modified_lines: Vec<&str> = modified.lines().collect();
    let common = bounded_common_line_count(&original_lines, &modified_lines) as u32;
    (
        modified_lines.len() as u32 - common,
        original_lines.len() as u32 - common,
    )
}

fn bounded_common_line_count(a: &[&str], b: &[&str]) -> usize {
    if a.len().saturating_mul(b.len()) <= MAX_LINE_DELTA_CELLS {
        return lcs_line_count(a, b);
    }

    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }

    let mut suffix = 0;
    while suffix + prefix < a.len()
        && suffix + prefix < b.len()
        && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix]
    {
        suffix += 1;
    }

    prefix + suffix
}

fn lcs_line_count(a: &[&str], b: &[&str]) -> usize {
    let mut prev = vec![0usize; b.len() + 1];
    let mut curr = vec![0usize; b.len() + 1];
    for left in a {
        for (j, right) in b.iter().enumerate() {
            curr[j + 1] = if left == right {
                prev[j] + 1
            } else {
                curr[j].max(prev[j + 1])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
        curr.fill(0);
    }
    prev[b.len()]
}

fn truncate_file_change_content(content: String) -> (String, bool) {
    if content.len() <= MAX_FILE_CHANGE_CONTENT_BYTES {
        return (content, false);
    }

    let mut end = MAX_FILE_CHANGE_CONTENT_BYTES.min(content.len());
    while end > 0 && !content.is_char_boundary(end) {
        end -= 1;
    }
    if let Some(last_newline) = content[..end].rfind('\n') {
        end = last_newline + 1;
    }

    let omitted = content.len() - end;
    let mut truncated = content[..end].to_string();
    truncated.push_str(&format!(
        "\n... [{omitted} 字节已省略，历史 Diff 仅保留前 {} 字节] ...\n",
        MAX_FILE_CHANGE_CONTENT_BYTES
    ));
    (truncated, true)
}

/// 对话中的消息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    /// 用户发送的消息
    User {
        /// 消息唯一 ID
        id: Uuid,
        /// 消息内容
        content: String,
        /// 发送时间戳
        timestamp: DateTime<Utc>,
    },
    /// 助手回复
    Assistant {
        /// 消息唯一 ID
        id: Uuid,
        /// 纯文本内容（若仅有工具调用则为 None）
        content: Option<String>,
        /// DeepSeek 思考内容
        #[serde(skip_serializing_if = "Option::is_none")]
        reasoning_content: Option<String>,
        /// 工具调用列表
        #[serde(default)]
        tool_calls: Vec<ToolCall>,
        /// 本轮助手实际应用的文件改动
        #[serde(default)]
        file_changes: Vec<FileChangeRecord>,
        /// 时间戳
        timestamp: DateTime<Utc>,
    },
    /// 工具执行结果
    Tool {
        /// 消息唯一 ID
        id: Uuid,
        /// 对应的工具调用 ID
        tool_call_id: String,
        /// 工具输出内容
        content: String,
        /// 工具是否执行失败
        is_error: bool,
        /// 时间戳
        timestamp: DateTime<Utc>,
    },
}

/// 对话结构体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    /// 唯一标识符（UUID v4）
    pub id: Uuid,
    /// 对话标题
    pub title: String,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 最后更新时间
    pub updated_at: DateTime<Utc>,
    /// 消息列表
    pub messages: Vec<Message>,
    /// 元数据
    pub metadata: ConversationMetadata,
}

/// 对话元数据
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConversationMetadata {
    /// 总 token 用量
    pub total_tokens: u64,
    /// 使用的模型
    pub model: String,
    /// 工作目录
    pub working_directory: Option<String>,
}

/// 对话摘要（用于列表展示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationSummary {
    /// 对话 ID
    pub id: Uuid,
    /// 标题
    pub title: String,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 最后更新时间
    pub updated_at: DateTime<Utc>,
    /// 消息数量
    pub message_count: usize,
}

// ── Message 构造方法 ──

impl Message {
    /// 创建用户消息
    pub fn user(content: impl Into<String>) -> Self {
        Message::User {
            id: Uuid::new_v4(),
            content: content.into(),
            timestamp: Utc::now(),
        }
    }

    /// 创建助手纯文本消息
    pub fn assistant_text(content: impl Into<String>) -> Self {
        Message::Assistant {
            id: Uuid::new_v4(),
            content: Some(content.into()),
            reasoning_content: None,
            tool_calls: Vec::new(),
            file_changes: Vec::new(),
            timestamp: Utc::now(),
        }
    }

    /// 创建助手消息（含工具调用）
    pub fn assistant_with_tools(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Message::Assistant {
            id: Uuid::new_v4(),
            content,
            reasoning_content: None,
            tool_calls,
            file_changes: Vec::new(),
            timestamp: Utc::now(),
        }
    }

    /// 创建助手消息（含文件改动记录）
    pub fn assistant_with_file_changes(
        content: impl Into<String>,
        reasoning_content: Option<String>,
        file_changes: Vec<FileChangeRecord>,
    ) -> Self {
        Message::Assistant {
            id: Uuid::new_v4(),
            content: Some(content.into()),
            reasoning_content,
            tool_calls: Vec::new(),
            file_changes,
            timestamp: Utc::now(),
        }
    }

    /// 创建工具结果消息
    pub fn tool_result(tool_call_id: String, content: String, is_error: bool) -> Self {
        Message::Tool {
            id: Uuid::new_v4(),
            tool_call_id,
            content,
            is_error,
            timestamp: Utc::now(),
        }
    }

    /// 获取消息 ID
    pub fn id(&self) -> Uuid {
        match self {
            Message::User { id, .. } | Message::Assistant { id, .. } | Message::Tool { id, .. } => {
                *id
            }
        }
    }

    /// 转换为 LLM 的 ChatMessage 格式
    pub fn to_chat_message(&self) -> ChatMessage {
        match self {
            Message::User { content, .. } => ChatMessage::user(content),
            Message::Assistant {
                content,
                tool_calls,
                reasoning_content,
                ..
            } => {
                let mut msg = if tool_calls.is_empty() {
                    ChatMessage::assistant(content.clone().unwrap_or_default())
                } else {
                    ChatMessage::assistant_with_tools(content.clone(), tool_calls.clone())
                };
                msg.reasoning_content = reasoning_content.clone();
                msg
            }
            Message::Tool {
                tool_call_id,
                content,
                is_error,
                ..
            } => ChatMessage::tool(tool_call_id.clone(), content.clone(), *is_error),
        }
    }

    /// 获取消息角色
    pub fn role(&self) -> &str {
        match self {
            Message::User { .. } => "user",
            Message::Assistant { .. } => "assistant",
            Message::Tool { .. } => "tool",
        }
    }

    /// 从引擎的 ChatMessage 转换为可持久化的 Message
    pub fn from_chat_message(msg: &ChatMessage) -> Option<Self> {
        match msg.role {
            Role::System => None,
            Role::User => Some(Message::User {
                id: Uuid::new_v4(),
                content: msg.content.clone().unwrap_or_default(),
                timestamp: Utc::now(),
            }),
            Role::Assistant => Some(Message::Assistant {
                id: Uuid::new_v4(),
                content: msg.content.clone(),
                reasoning_content: msg.reasoning_content.clone(),
                tool_calls: msg.tool_calls.clone().unwrap_or_default(),
                file_changes: Vec::new(),
                timestamp: Utc::now(),
            }),
            Role::Tool => {
                let content = msg.content.clone().unwrap_or_default();
                let is_error = content.starts_with("[工具执行错误]");
                Some(Message::Tool {
                    id: Uuid::new_v4(),
                    tool_call_id: msg.tool_call_id.clone().unwrap_or_default(),
                    content,
                    is_error,
                    timestamp: Utc::now(),
                })
            }
        }
    }

    /// 获取消息内容（用于摘要生成）
    pub fn content(&self) -> &str {
        match self {
            Message::User { content, .. } => content,
            Message::Assistant { content, .. } => content.as_deref().unwrap_or(""),
            Message::Tool { content, .. } => content,
        }
    }
}

// ── Conversation 方法 ──

impl Conversation {
    /// 创建新对话
    pub fn new(title: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            created_at: now,
            updated_at: now,
            messages: Vec::new(),
            metadata: ConversationMetadata::default(),
        }
    }

    /// 追加消息
    pub fn push_message(&mut self, message: Message) {
        self.messages.push(message);
        self.updated_at = Utc::now();
    }

    /// 获取消息数量
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    /// 生成摘要信息
    pub fn to_summary(&self) -> ConversationSummary {
        ConversationSummary {
            id: self.id,
            title: self.title.clone(),
            created_at: self.created_at,
            updated_at: self.updated_at,
            message_count: self.messages.len(),
        }
    }

    /// 将所有消息转换为 ChatMessage 列表（用于 LLM 请求）
    pub fn to_chat_messages(&self) -> Vec<ChatMessage> {
        self.messages.iter().map(|m| m.to_chat_message()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_change_counts_added_and_removed_lines() {
        let change = FileChangeRecord::new(
            "/tmp/a.rs",
            "fn main() {\n    old();\n}\n",
            "fn main() {\n    new();\n    extra();\n}\n",
            "call_1",
            "edit_file",
        );

        assert_eq!(change.added_lines, 2);
        assert_eq!(change.removed_lines, 1);
    }

    #[test]
    fn assistant_without_file_changes_deserializes_as_empty() {
        let json = r#"{
            "type": "Assistant",
            "id": "00000000-0000-0000-0000-000000000001",
            "content": "done",
            "tool_calls": [],
            "timestamp": "2026-06-24T00:00:00Z"
        }"#;

        let message: Message = serde_json::from_str(json).expect("old assistant message");
        match message {
            Message::Assistant { file_changes, .. } => assert!(file_changes.is_empty()),
            _ => panic!("expected assistant"),
        }
    }

    #[test]
    fn old_file_change_records_default_truncation_flags() {
        let json = r#"{
            "path": "src/a.rs",
            "original": "",
            "modified": "fn main() {}\n",
            "added_lines": 1,
            "removed_lines": 0,
            "tool_call_id": "call_1",
            "tool_name": "write_file",
            "timestamp": "2026-06-24T00:00:00Z"
        }"#;

        let change: FileChangeRecord = serde_json::from_str(json).expect("old file change record");

        assert!(!change.original_truncated);
        assert!(!change.modified_truncated);
    }

    #[test]
    fn assistant_with_file_changes_round_trips() {
        let change = FileChangeRecord::new("src/a.rs", "", "fn main() {}\n", "call_1", "write_file");
        let message = Message::assistant_with_file_changes("done", None, vec![change]);

        let json = serde_json::to_string(&message).expect("serialize");
        let restored: Message = serde_json::from_str(&json).expect("deserialize");

        match restored {
            Message::Assistant { file_changes, .. } => {
                assert_eq!(file_changes.len(), 1);
                assert_eq!(file_changes[0].path, "src/a.rs");
                assert_eq!(file_changes[0].added_lines, 1);
                assert_eq!(file_changes[0].removed_lines, 0);
                assert!(!file_changes[0].original_truncated);
                assert!(!file_changes[0].modified_truncated);
            }
            _ => panic!("expected assistant"),
        }
    }

    #[test]
    fn file_change_truncates_large_content_but_keeps_line_counts() {
        let original = "same\n";
        let modified = format!("same\n{}", "x\n".repeat(90_000));

        let change = FileChangeRecord::new("src/large.txt", original, modified, "call_1", "write_file");

        assert!(!change.original_truncated);
        assert!(change.modified_truncated);
        assert!(change.modified.len() < 81_000);
        assert_eq!(change.added_lines, 90_000);
        assert_eq!(change.removed_lines, 0);
    }
}
