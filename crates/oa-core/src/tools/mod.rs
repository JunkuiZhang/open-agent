//! 工具系统模块。
//!
//! 定义 Tool trait、ToolRegistry 注册表以及所有内置工具。
//! 工具系统是 Open-Agent 可扩展性的核心。

pub mod bash;
pub mod edit_file;
pub mod glob;
pub mod grep;
pub mod list_dir;
pub mod project_context;
pub mod read_file;
pub mod write_file;

mod registry;
mod trait_def;

use std::path::{Path, PathBuf};

pub use registry::ToolRegistry;
pub use trait_def::{Tool, ToolDefinition, ToolFunctionDef, ToolOutput};

/// 校验并解析文件路径，防止目录穿越攻击。
///
/// 确保路径在 workspace_root 内且不包含 `..` 穿越。
pub fn validate_path(path_str: &str, workspace_root: &Path) -> Result<PathBuf, String> {
    let path = Path::new(path_str);

    // 必须是绝对路径或可解析的相对路径
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        workspace_root.join(path)
    };

    // 规范化路径
    let canonical =
        std::fs::canonicalize(&resolved).map_err(|e| format!("无法解析路径 {path_str}：{e}"))?;

    // 校验在工作目录内
    let canonical_root =
        std::fs::canonicalize(workspace_root).unwrap_or_else(|_| workspace_root.to_path_buf());

    if !canonical.starts_with(&canonical_root) {
        return Err(format!(
            "路径超出工作目录范围：{path_str}。所有文件操作必须在项目目录内进行。"
        ));
    }

    Ok(canonical)
}
