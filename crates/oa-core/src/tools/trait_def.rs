//! Tool trait 定义。
//!
//! 所有工具必须实现此 trait。工具执行结果通过 ToolOutput 返回。
//! ToolDefinition 用于发送给 LLM 的工具 schema。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 工具执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    /// 文本结果（或错误信息）
    pub content: String,
    /// 工具是否执行失败
    pub is_error: bool,
}

/// 工具定义（用于发送给 LLM）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub type_: String,
    pub function: ToolFunctionDef,
}

/// 工具函数定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl ToolOutput {
    /// 创建成功结果
    pub fn success(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            is_error: false,
        }
    }

    /// 创建错误结果
    pub fn error(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            is_error: true,
        }
    }
}

/// 所有工具必须实现此 trait
#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    /// 工具唯一名称（function-calling 中使用）
    fn name(&self) -> &'static str;

    /// 给 LLM 阅读的工具描述
    fn description(&self) -> &'static str;

    /// 参数 JSON Schema（OpenAI parameters 字段）
    fn schema(&self) -> Value;

    /// 执行工具，传入已解析的 JSON 参数
    async fn call(&self, args: Value) -> ToolOutput;

    /// 转换为 ToolDefinition 供 API 请求使用
    fn to_definition(&self) -> ToolDefinition {
        ToolDefinition {
            type_: "function".into(),
            function: ToolFunctionDef {
                name: self.name().to_string(),
                description: self.description().to_string(),
                parameters: self.schema(),
            },
        }
    }
}
