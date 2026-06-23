//! LLM 相关类型定义。
//!
//! 包括 ChatMessage、Role、ToolCall、LLMRequest、LLMResponse、
//! Chunk（流式增量）等，全部实现 Serde 序列化，对应 OpenAI 在线格式。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 消息角色
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// 单条对话消息（OpenAI 在线格式）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// DeepSeek 思考内容（thinking/reasoning 模式下必须回传）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    /// 工具调用列表（仅 assistant 消息可能有）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// 工具调用 ID（仅 tool 消息需要）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// 发送工具消息时的名称（可选）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// 工具调用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub type_: String, // 始终为 "function"
    pub function: ToolFunctionCall,
}

/// 工具函数调用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionCall {
    pub name: String,
    /// JSON 字符串格式的参数
    pub arguments: String,
}

/// 工具定义（发送给 LLM 的 tools 数组中）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDef {
    #[serde(rename = "type")]
    pub type_: String,
    pub function: ToolFunctionDef,
}

/// 工具函数定义（含 JSON Schema 参数描述）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

/// 发送给 LLM 的请求
#[derive(Debug, Clone, Serialize)]
pub struct LlmRequest<'a> {
    pub model: String,
    pub messages: &'a [ChatMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<&'a [ToolDef]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// DeepSeek reasoning_effort，非 DeepSeek 模型忽略
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<crate::config::settings::ReasoningEffort>,
}

/// LLM 的非流式响应
#[derive(Debug, Clone, Deserialize)]
pub struct LlmResponse {
    pub id: Option<String>,
    pub object: Option<String>,
    pub created: Option<u64>,
    pub model: Option<String>,
    pub choices: Vec<Choice>,
    pub usage: Option<TokenUsage>,
}

/// 响应中的单个选择
#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
    pub index: u32,
    pub message: ChoiceMessage,
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// Choice 中的消息
#[derive(Debug, Clone, Deserialize)]
pub struct ChoiceMessage {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    /// DeepSeek 思考内容
    #[serde(default)]
    pub reasoning_content: Option<String>,
    #[serde(default)]
    pub tool_calls: Option<Vec<ToolCall>>,
}

/// 流式响应的单个增量块（SSE 数据解析后）
#[derive(Debug, Clone, Deserialize)]
pub struct StreamChunk {
    pub id: Option<String>,
    pub object: Option<String>,
    pub created: Option<u64>,
    pub model: Option<String>,
    pub choices: Vec<StreamChoice>,
    pub usage: Option<TokenUsage>,
}

/// 流式响应中的单个选择
#[derive(Debug, Clone, Deserialize)]
pub struct StreamChoice {
    pub index: u32,
    pub delta: StreamDelta,
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// 流式增量
#[derive(Debug, Clone, Deserialize)]
pub struct StreamDelta {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    /// DeepSeek 思考内容
    #[serde(default)]
    pub reasoning_content: Option<String>,
    #[serde(default)]
    pub tool_calls: Option<Vec<StreamToolCallDelta>>,
}

/// 流式工具调用的增量（字段可能不完整，需客户端拼接）
#[derive(Debug, Clone, Deserialize)]
pub struct StreamToolCallDelta {
    #[serde(default)]
    pub index: Option<u32>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "type")]
    #[serde(default)]
    pub type_: Option<String>,
    #[serde(default)]
    pub function: Option<StreamFunctionDelta>,
}

/// 流式工具函数调用的增量
#[derive(Debug, Clone, Deserialize)]
pub struct StreamFunctionDelta {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arguments: Option<String>,
}

/// Token 用量统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

// ── ChatMessage 构造辅助方法 ──

impl ChatMessage {
    /// 创建 system 消息
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: Role::System,
            content: Some(content.into()),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    /// 创建 user 消息
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: Some(content.into()),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    /// 创建 assistant 消息（纯文本）
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: Some(content.into()),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    /// 创建 assistant 消息（带 reasoning_content）
    pub fn assistant_with_reasoning(
        content: impl Into<String>,
        reasoning_content: impl Into<String>,
    ) -> Self {
        Self {
            role: Role::Assistant,
            content: Some(content.into()),
            reasoning_content: Some(reasoning_content.into()),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    /// 创建 assistant 消息（带工具调用）
    pub fn assistant_with_tools(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self {
            role: Role::Assistant,
            content,
            reasoning_content: None,
            tool_calls: Some(tool_calls),
            tool_call_id: None,
            name: None,
        }
    }

    /// 创建 tool 消息（工具执行结果）
    pub fn tool(tool_call_id: String, content: String, is_error: bool) -> Self {
        let content = if is_error {
            format!("[工具执行错误] {content}")
        } else {
            content
        };
        Self {
            role: Role::Tool,
            content: Some(content),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: Some(tool_call_id),
            name: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_normal_deepseek_response() {
        let response: LlmResponse = serde_json::from_str(
            r#"{
                "id": "abc",
                "object": "chat.completion",
                "created": 1710000000,
                "model": "deepseek-chat",
                "choices": [{
                    "index": 0,
                    "message": {
                        "role": "assistant",
                        "content": "完成"
                    },
                    "finish_reason": "stop"
                }],
                "usage": {
                    "prompt_tokens": 10,
                    "completion_tokens": 2,
                    "total_tokens": 12
                }
            }"#,
        )
        .expect("valid response");

        assert_eq!(response.model.as_deref(), Some("deepseek-chat"));
        assert_eq!(response.choices[0].message.content.as_deref(), Some("完成"));
        assert_eq!(response.usage.unwrap().total_tokens, 12);
    }

    #[test]
    fn parses_tool_call_response() {
        let response: LlmResponse = serde_json::from_str(
            r#"{
                "choices": [{
                    "index": 0,
                    "message": {
                        "role": "assistant",
                        "content": null,
                        "tool_calls": [{
                            "id": "call_1",
                            "type": "function",
                            "function": {
                                "name": "read_file",
                                "arguments": "{\"path\":\"/tmp/a.txt\"}"
                            }
                        }]
                    },
                    "finish_reason": "tool_calls"
                }]
            }"#,
        )
        .expect("valid tool response");

        let tool_calls = response.choices[0]
            .message
            .tool_calls
            .as_ref()
            .expect("tool calls");
        assert_eq!(tool_calls.len(), 1);
        assert_eq!(tool_calls[0].id, "call_1");
        assert_eq!(tool_calls[0].function.name, "read_file");
        assert_eq!(tool_calls[0].function.arguments, r#"{"path":"/tmp/a.txt"}"#);
    }

    #[test]
    fn tool_error_message_round_trips() {
        let message = ChatMessage::tool("call_1".into(), "文件不存在".into(), true);
        let json = serde_json::to_value(&message).expect("serialize tool message");

        assert_eq!(json["role"], "tool");
        assert_eq!(json["tool_call_id"], "call_1");
        assert_eq!(json["content"], "[工具执行错误] 文件不存在");

        let parsed: ChatMessage = serde_json::from_value(json).expect("deserialize tool message");
        assert_eq!(parsed.role, Role::Tool);
        assert_eq!(parsed.tool_call_id.as_deref(), Some("call_1"));
        assert_eq!(parsed.content.as_deref(), Some("[工具执行错误] 文件不存在"));
    }

    #[test]
    fn invalid_response_fixture_fails_to_parse() {
        let err = serde_json::from_str::<LlmResponse>(
            r#"{
                "choices": [{
                    "index": 0,
                    "message": "not an object"
                }]
            }"#,
        )
        .expect_err("invalid response must fail");

        assert!(err.to_string().contains("invalid type"));
    }
}
