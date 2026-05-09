//! 消息类型定义。
//!
//! 定义 Message 枚举（User、Assistant、Tool）
//! 和 Conversation 结构体（消息列表 + 元数据）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::llm::types::{ChatMessage, Role, ToolCall};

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
