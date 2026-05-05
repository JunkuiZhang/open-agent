//! 项目命令处理器。
//!
//! get_project_context（扫描项目目录 + Git 状态）。

use std::path::Path;

use oa_core::project::context::build_context;
use tauri::State;

use crate::state::AppState;

/// 获取项目上下文（扫描项目 + Git 状态）
#[tauri::command]
pub async fn get_project_context(
    _state: State<'_, AppState>,
    path: String,
) -> Result<serde_json::Value, String> {
    let root = Path::new(&path);
    if !root.exists() {
        return Err(format!("目录不存在：{path}"));
    }

    let ctx = build_context(root);

    Ok(serde_json::json!({
        "root": ctx.root,
        "projectType": ctx.project_type,
        "fileSummary": ctx.file_summary,
        "gitSummary": ctx.git_summary,
        "contextText": ctx.context_text,
    }))
}

/// 获取 Git 状态
#[tauri::command]
pub async fn get_git_status(
    _state: State<'_, AppState>,
    path: String,
) -> Result<serde_json::Value, String> {
    let root = Path::new(&path);
    let git_info = oa_core::project::git::get_git_info(root);

    match git_info {
        Some(info) => Ok(serde_json::json!({
            "repoRoot": info.repo_root.display().to_string(),
            "currentBranch": info.current_branch,
            "hasChanges": info.has_changes,
            "stagedCount": info.staged_changes.len(),
            "unstagedCount": info.unstaged_changes.len(),
            "untrackedCount": info.untracked_files.len(),
            "recentCommits": info.recent_commits.iter().map(|c| {
                serde_json::json!({
                    "hash": c.hash,
                    "message": c.message,
                    "author": c.author,
                    "date": c.date,
                })
            }).collect::<Vec<_>>(),
        })),
        None => Ok(serde_json::json!({
            "message": "未找到 Git 仓库",
        })),
    }
}
