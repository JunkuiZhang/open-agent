//! MCP 协议类型定义。
//!
//! 包含配置、JSON-RPC 消息、工具定义和权限控制。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// MCP 服务器配置（从 .mcp.json 加载）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    /// stdio: 启动命令
    #[serde(default)]
    pub command: Option<String>,
    /// stdio: 命令参数
    #[serde(default)]
    pub args: Vec<String>,
    /// stdio: 环境变量
    #[serde(default)]
    pub env: HashMap<String, String>,
    /// SSE/HTTP: 服务器 URL（Phase 2）
    #[serde(default)]
    pub url: Option<String>,
    /// HTTP 请求头（Phase 2）
    #[serde(default)]
    pub headers: HashMap<String, String>,
    /// 权限级别：allow | ask | deny（默认 ask）
    #[serde(default)]
    pub permission: Option<McpPermission>,
}

/// MCP 权限级别
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum McpPermission {
    /// 自动批准，无需用户确认
    Allow,
    /// 每次调用询问用户
    Ask,
    /// 禁止使用
    Deny,
}

/// MCP 配置文件（项目根/.mcp.json 或 ~/.open-agent/mcp.json）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    #[serde(default, rename = "mcpServers")]
    pub mcp_servers: HashMap<String, McpServerConfig>,
}

/// 从 tools/list 返回的 MCP 工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolDef {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

// ── JSON-RPC 内部类型 ──

#[derive(Debug, Serialize)]
pub(crate) struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: u64,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct JsonRpcResponse {
    #[allow(dead_code)]
    pub jsonrpc: String,
    pub id: u64,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct JsonRpcError {
    pub code: i64,
    pub message: String,
}


// ── 错误类型 ──

#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("MCP server '{0}' 缺少 command 字段")]
    MissingCommand(String),
    #[error("MCP server '{0}' 启动失败：{1}")]
    Spawn(String, #[source] std::io::Error),
    #[error("MCP server '{0}' 缺少 stdio")]
    NoStdio(String),
    #[error("MCP server '{0}' 协议错误：{1}")]
    Protocol(String, String),
    #[error("MCP 工具 '{0}' 返回错误 ({1}): {2}")]
    ToolError(String, i64, String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("MCP server '{0}' 响应超时（{1}s）")]
    Timeout(String, u64),
    #[error("MCP server '{0}' 连接断开")]
    Disconnected(String),
    #[error("MCP 错误：{0}")]
    Other(String),
}

impl From<String> for McpError {
    fn from(s: String) -> Self {
        McpError::Other(s)
    }
}
