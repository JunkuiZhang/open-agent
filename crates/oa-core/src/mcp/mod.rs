//! MCP (Model Context Protocol) 集成模块。
//!
//! 通过 stdio transport 连接外部 MCP server，
//! 将其工具以 `mcp__{server}__{tool}` 格式注入 LLM 上下文。

pub mod client;
pub mod manager;
pub mod types;

pub use manager::{MCP_PREFIX, McpManager, load_mcp_config};
pub use types::{McpConfig, McpError, McpPermission, McpServerConfig, McpToolDef};
