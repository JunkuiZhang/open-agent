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
pub use trait_def::{Tool, ToolContext, ToolDefinition, ToolFunctionDef, ToolOutput};

/// 检查是否已设置工作空间（前端不应传此标记，仅用于后端防护）
pub fn check_workspace_set(root: &Path) -> Result<(), String> {
    // temp dir 作为"未设置工作空间"的标记
    let temp = std::env::temp_dir();
    if root.starts_with(&temp) {
        return Err("未打开工作空间。请使用 /open-project 选择项目文件夹后再操作文件。".into());
    }
    Ok(())
}

/// 校验并解析文件路径，防止目录穿越攻击。
///
/// 支持尚不存在的文件路径（通过校验父目录），使 write_file 等工具可创建新文件。
pub fn validate_path(path_str: &str, workspace_root: &Path) -> Result<PathBuf, String> {
    check_workspace_set(workspace_root)?;
    let path = Path::new(path_str);

    // 解析为绝对路径
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        workspace_root.join(path)
    };

    // 词法规范化：消除 . 和 .. 而不依赖文件系统存在
    let normalized = normalize_path(&resolved);

    // 规范化工作空间根目录
    let canonical_root =
        std::fs::canonicalize(workspace_root).unwrap_or_else(|_| workspace_root.to_path_buf());

    // 尝试规范化目标路径；若不存在则规范化最近存在的父目录
    let canonical = match std::fs::canonicalize(&normalized) {
        Ok(c) => c,
        Err(_) => {
            // 文件不存在 → 向上查找存在的祖先目录并规范化
            let parent = normalized
                .parent()
                .filter(|p| p.exists())
                .ok_or_else(|| format!("无法解析路径 {path_str}：父目录不存在"))?;
            let canonical_parent = std::fs::canonicalize(parent)
                .map_err(|e| format!("无法解析路径 {path_str}：{e}"))?;
            // 将规范化后的父目录与文件名拼接
            canonical_parent.join(
                normalized
                    .file_name()
                    .ok_or_else(|| format!("路径无文件名：{path_str}"))?,
            )
        }
    };

    // 校验在工作目录内
    if !canonical.starts_with(&canonical_root) {
        return Err(format!(
            "路径超出工作目录范围：{path_str}。所有文件操作必须在项目目录内进行。"
        ));
    }

    Ok(canonical)
}

/// 词法路径规范化：消除 `..` 和 `.` 段，不访问文件系统
fn normalize_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();

    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                components.pop();
            }
            std::path::Component::CurDir => {}
            c => components.push(c),
        }
    }

    if components.is_empty() {
        PathBuf::from("/")
    } else {
        components.iter().collect()
    }
}
