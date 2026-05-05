//! 工具系统模块。
//!
//! 定义 Tool trait、ToolRegistry 注册表以及所有内置工具。
//! 工具系统是 Open-Agent 可扩展性的核心。

pub mod bash;
pub mod edit_file;
pub mod glob;
pub mod grep;
pub mod list_dir;
pub mod read_file;
pub mod write_file;

mod registry;
mod trait_def;

pub use registry::ToolRegistry;
pub use trait_def::{Tool, ToolOutput, ToolDefinition, ToolFunctionDef};
