//! 工作空间命令处理器。
//!
//! 管理项目工作空间的设置和获取。

use std::path::PathBuf;

use tauri::State;
use tracing::info;

use crate::state::AppState;

/// 设置工作空间路径
#[tauri::command]
pub fn set_workspace(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("目录不存在：{path}"));
    }
    if !p.is_dir() {
        return Err(format!("路径不是目录：{path}"));
    }

    *state.workspace_path.write() = Some(p);
    info!("工作空间已设置为：{path}");

    // 通知前端工作空间已变更
    state
        .emitter
        .emit_event("workspace:changed", serde_json::json!({ "path": path }));

    Ok(())
}

/// 获取当前工作空间路径
#[tauri::command]
pub fn get_workspace(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let path = state.workspace_path.read();
    Ok(path.as_ref().map(|p| p.display().to_string()))
}

/// 打开文件夹选择对话框，返回用户选择的路径
#[tauri::command]
pub async fn open_folder_dialog(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let result = app
        .dialog()
        .file()
        .add_filter("所有文件", &["*"])
        .blocking_pick_folder();

    Ok(result.map(|p| p.to_string()))
}
