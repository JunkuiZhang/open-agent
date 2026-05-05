//! 项目命令处理器。
//!
//! get_project_context（扫描项目目录）、
//! get_git_status（获取 Git 仓库状态）。

use tauri::State;

use crate::state::AppState;

/// 获取项目上下文
#[tauri::command]
pub async fn get_project_context(
    _state: State<'_, AppState>,
    path: String,
) -> Result<serde_json::Value, String> {
    // TODO: 集成 oa-core 的 project 模块（尚未实现）
    Ok(serde_json::json!({
        "path": path,
        "message": "项目上下文扫描功能尚未实现",
    }))
}

/// 获取 Git 状态
#[tauri::command]
pub async fn get_git_status(
    _state: State<'_, AppState>,
    path: String,
) -> Result<serde_json::Value, String> {
    // TODO: 集成 oa-core 的 project/git 模块（尚未实现）
    Ok(serde_json::json!({
        "path": path,
        "message": "Git 状态功能尚未实现",
    }))
}
