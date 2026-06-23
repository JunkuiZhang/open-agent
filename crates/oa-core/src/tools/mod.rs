//! 工具系统模块。
//!
//! 定义 Tool trait、ToolRegistry 注册表以及所有内置工具。
//! 工具系统是 Open-Agent 可扩展性的核心。

pub mod agent;
pub mod ask_user_question;
pub mod bash;
pub mod edit_file;
pub mod enter_plan_mode;
pub mod exit_plan_mode;
pub mod glob;
pub mod grep;
pub mod list_dir;
pub mod plan_write;
pub mod project_context;
pub mod read_file;
pub mod skill;
pub mod task_tracker;
pub mod web_fetch;
pub mod web_search;
pub mod write_file;

mod registry;
mod trait_def;

use std::path::{Path, PathBuf};

pub use registry::ToolRegistry;
pub use task_tracker::{Task, load_tasks};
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

/// 目录遍历条目引用（避免每次 clone PathBuf）
pub struct DirEntryRef<'a> {
    pub path: &'a Path,
    pub name: &'a str,
    pub is_dir: bool,
}

/// 共享目录遍历器。
///
/// 递归遍历目录，自动跳过 `.`、`target`、`node_modules`。
/// 通过回调处理每个条目：返回 false 停止遍历，返回 true 继续。
///
/// `root` - 遍历根目录
/// `max_depth` - None 不限深度
/// `on_entry` - 回调：(entry, depth) -> bool（false = 停止）
pub fn walk_dir<F>(root: &Path, max_depth: Option<usize>, on_entry: &mut F)
where
    F: FnMut(DirEntryRef, usize) -> bool,
{
    walk_dir_inner(root, 1, max_depth, on_entry);
}

fn walk_dir_inner<F>(dir: &Path, depth: usize, max_depth: Option<usize>, on_entry: &mut F)
where
    F: FnMut(DirEntryRef, usize) -> bool,
{
    if let Some(max) = max_depth {
        if depth > max {
            return;
        }
    }
    let list = match std::fs::read_dir(dir) {
        Ok(l) => l,
        Err(_) => return,
    };
    for entry in list.filter_map(|e| e.ok()) {
        let path = entry.path();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let name_str = entry.file_name();
        let name = name_str.to_string_lossy();

        if is_dir && (name.starts_with('.') || name == "target" || name == "node_modules") {
            continue;
        }

        let entry_ref = DirEntryRef {
            path: &path,
            name: &name,
            is_dir,
        };

        if !on_entry(entry_ref, depth) {
            return;
        }

        if is_dir {
            walk_dir_inner(&path, depth + 1, max_depth, on_entry);
        }
    }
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
        #[cfg(unix)]
        {
            PathBuf::from("/")
        }
        #[cfg(windows)]
        {
            PathBuf::from("\\")
        }
    } else {
        components.iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn workspace_tempdir() -> TempDir {
        tempfile::Builder::new()
            .prefix("open-agent-tools-test-")
            .tempdir_in(std::env::current_dir().expect("current dir"))
            .expect("temp dir")
    }

    #[test]
    fn validate_path_allows_existing_file_inside_workspace() {
        let tmp = workspace_tempdir();
        let root = tmp.path().join("workspace");
        std::fs::create_dir_all(&root).expect("create workspace");
        let file = root.join("src.txt");
        std::fs::write(&file, "ok").expect("write file");

        let resolved = validate_path("src.txt", &root).expect("path should be valid");

        assert_eq!(resolved, std::fs::canonicalize(file).expect("canonical file"));
    }

    #[test]
    fn validate_path_rejects_parent_traversal_outside_workspace() {
        let tmp = workspace_tempdir();
        let root = tmp.path().join("workspace");
        std::fs::create_dir_all(&root).expect("create workspace");

        let err = validate_path("../outside.txt", &root).expect_err("path should be rejected");

        assert!(err.contains("路径超出工作目录范围"));
    }

    #[cfg(unix)]
    #[test]
    fn validate_path_rejects_symlink_to_outside_workspace() {
        use std::os::unix::fs::symlink;

        let tmp = workspace_tempdir();
        let root = tmp.path().join("workspace");
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&root).expect("create workspace");
        std::fs::create_dir_all(&outside).expect("create outside");
        let outside_file = outside.join("secret.txt");
        std::fs::write(&outside_file, "secret").expect("write outside");
        symlink(&outside_file, root.join("link.txt")).expect("create symlink");

        let err = validate_path("link.txt", &root).expect_err("symlink should be rejected");

        assert!(err.contains("路径超出工作目录范围"));
    }

    #[test]
    fn validate_path_allows_new_file_when_parent_exists() {
        let tmp = workspace_tempdir();
        let root = tmp.path().join("workspace");
        let dir = root.join("src");
        std::fs::create_dir_all(&dir).expect("create dir");

        let resolved = validate_path("src/new.txt", &root).expect("new file should be valid");

        assert_eq!(resolved, std::fs::canonicalize(dir).unwrap().join("new.txt"));
    }
}
