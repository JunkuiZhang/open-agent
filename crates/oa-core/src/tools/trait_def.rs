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

/// 工具执行上下文（运行时注入，无需在工具构造时绑定）
#[derive(Debug, Clone)]
pub struct ToolContext {
    /// 当前工作空间根目录
    pub workspace_root: std::path::PathBuf,
    /// 工具执行超时（毫秒）
    pub timeout_ms: u64,
    /// 预览模式：不实际修改文件，仅返回将要变更的内容
    pub dry_run: bool,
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

/// 工具元数据（无需虚函数调用的快速查询）。
///
/// 在注册时从 Tool trait 提取，存储在 ToolRegistry 中
/// 用于权限检查、并发控制和 UI 渲染。
#[derive(Debug, Clone)]
pub struct ToolMetadata {
    pub name: &'static str,
    pub description: &'static str,
    pub is_read_only: bool,
    pub is_file_writer: bool,
    pub is_concurrency_safe: bool,
    pub requires_user_interaction: bool,
    pub max_result_size_chars: usize,
}

impl ToolMetadata {
    /// 从 Tool trait 提取元数据
    pub fn from_tool(tool: &dyn Tool) -> Self {
        Self {
            name: tool.name(),
            description: tool.description(),
            is_read_only: tool.is_read_only(),
            is_file_writer: tool.is_file_writer(),
            is_concurrency_safe: tool.is_concurrency_safe(),
            requires_user_interaction: tool.requires_user_interaction(),
            max_result_size_chars: tool.max_result_size_chars(),
        }
    }
}

/// 所有工具必须实现此 trait
///
/// 工具实例不含工作空间状态——运行时上下文（workspace_root 等）
/// 通过 ToolContext 参数传入，使得单个 ToolRegistry 可全局复用。
#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    /// 工具唯一名称（function-calling 中使用）
    fn name(&self) -> &'static str;

    /// 给 LLM 阅读的工具描述
    fn description(&self) -> &'static str;

    /// 参数 JSON Schema（OpenAI parameters 字段）
    fn schema(&self) -> Value;

    /// 执行工具，传入执行上下文和已解析的 JSON 参数
    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput;

    /// 是否为只读工具（不修改文件、不执行命令）
    /// 默认 false，只读工具需要显式覆盖为 true
    fn is_read_only(&self) -> bool {
        false
    }

    /// 是否为文件写入工具（write_file / edit_file）
    /// 在 Edit 模式下触发 propose-then-apply 流程
    fn is_file_writer(&self) -> bool {
        false
    }

    /// 是否可以与其他并发安全工具同时执行。
    /// 只读工具默认并发安全，写入/执行工具默认不安全。
    /// 流式工具执行器据此决定是否在 LLM 输出期间提前执行。
    fn is_concurrency_safe(&self) -> bool {
        self.is_read_only()
    }

    /// 工具结果的最大字符数（超出部分在 snip 压缩时截断）。
    /// 默认 100KB，大输出工具（如 web_fetch）可调高。
    fn max_result_size_chars(&self) -> usize {
        100_000
    }

    /// 是否需要用户交互（如 enter_plan_mode、exit_plan_mode）
    fn requires_user_interaction(&self) -> bool {
        false
    }

    /// 从工具参数中提取操作的文件路径（用于上下文雷达跟踪）
    fn file_path_from_args<'a>(&self, args: &'a Value) -> Option<&'a str> {
        let _ = args;
        None
    }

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
