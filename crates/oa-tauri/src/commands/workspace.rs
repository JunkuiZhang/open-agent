//! 工作空间命令处理器 + 持久化。

use std::fs;
use std::path::PathBuf;

use tauri::State;
use tracing::{info, warn};

use crate::state::AppState;

fn workspace_file() -> PathBuf {
    let dir = oa_core::config::file::data_dir();
    let _ = fs::create_dir_all(&dir);
    dir.join("workspace.txt")
}

/// 加载上次保存的工作空间路径
pub fn load_persisted_workspace() -> Option<PathBuf> {
    let path = workspace_file();
    if !path.exists() {
        return None;
    }
    match fs::read_to_string(&path) {
        Ok(s) if !s.trim().is_empty() => {
            let p = PathBuf::from(s.trim());
            if p.exists() && p.is_dir() {
                info!("从磁盘恢复工作空间：{}", p.display());
                return Some(p);
            }
            warn!("持久化的工作空间路径不存在：{}", p.display());
            None
        }
        _ => None,
    }
}

fn save_workspace_file(p: &PathBuf) {
    if let Err(e) = fs::write(workspace_file(), p.display().to_string()) {
        warn!("保存工作空间路径失败：{e}");
    }
}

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

    save_workspace_file(&p);
    *state.workspace_path.write() = Some(p);
    info!("工作空间已设置为：{path}");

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
