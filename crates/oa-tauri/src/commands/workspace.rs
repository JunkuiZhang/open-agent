//! 工作空间命令处理器 + 持久化（与对话绑定）。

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

pub fn load_persisted_workspace() -> Option<PathBuf> {
    let path = workspace_file();
    if !path.exists() {
        return None;
    }
    match fs::read_to_string(&path) {
        Ok(s) if !s.trim().is_empty() => {
            let p = PathBuf::from(s.trim());
            if p.exists() && p.is_dir() {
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

/// 设置工作空间（绑定到当前对话的元数据）
#[tauri::command]
pub fn set_workspace(
    state: State<'_, AppState>,
    path: String,
    conversation_id: Option<String>,
    trust_project_config: Option<bool>,
) -> Result<serde_json::Value, String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("目录不存在：{path}"));
    }
    if !p.is_dir() {
        return Err(format!("路径不是目录：{path}"));
    }

    let risks = project_config_risks(&p);
    if !risks.is_empty() && !trust_project_config.unwrap_or(false) {
        return Ok(serde_json::json!({
            "requiresTrust": true,
            "path": path,
            "risks": risks,
        }));
    }

    save_workspace_file(&p);

    // 存储到对话元数据
    if let Some(id_str) = &conversation_id {
        if let Ok(conv_id) = uuid::Uuid::try_parse(id_str) {
            if let Err(e) = state
                .conversation_store
                .write()
                .set_working_directory(conv_id, path.clone())
            {
                warn!("保存对话工作空间失败：{e}");
            }
        }
    }

    state.reload_skills(Some(&p));
    state.reload_hooks(Some(&p));

    // 异步加载 MCP 配置（避免阻塞 workspace 切换响应）
    let mcp_state = state.mcp_manager.clone();
    let p_clone = p.clone();
    tauri::async_runtime::spawn(async move {
        let config = oa_core::mcp::load_mcp_config(Some(&p_clone));
        let mcp = oa_core::mcp::McpManager::from_config(&config).await;
        if mcp.is_empty() {
            *mcp_state.write().expect("mcp_manager lock") = None;
        } else {
            info!("MCP 已初始化");
            *mcp_state.write().expect("mcp_manager lock") = Some(std::sync::Arc::new(mcp));
        }
    });

    *state.workspace_path.write() = Some(p);
    info!("工作空间已设置为：{path}");

    state.emitter.emit_event(
        "workspace:changed",
        serde_json::json!({ "path": path, "conversationId": conversation_id }),
    );

    Ok(serde_json::json!({
        "requiresTrust": false,
        "path": path,
    }))
}

/// 获取指定对话的工作空间（优先从元数据读取）
#[tauri::command]
pub fn get_workspace(
    state: State<'_, AppState>,
    conversation_id: Option<String>,
) -> Result<Option<String>, String> {
    if let Some(id_str) = &conversation_id {
        if let Ok(conv_id) = uuid::Uuid::try_parse(id_str) {
            let store = state.conversation_store.read();
            if let Some(conv) = store.get(conv_id) {
                if let Some(ref wd) = conv.metadata.working_directory {
                    return Ok(Some(wd.clone()));
                }
            }
        }
    }
    let path = state.workspace_path.read();
    Ok(path.as_ref().map(|p| p.display().to_string()))
}

/// 打开文件夹选择对话框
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

fn project_config_risks(workspace: &std::path::Path) -> Vec<&'static str> {
    let mut risks = Vec::new();
    if workspace.join(".open-agent").join("hooks.json").exists() {
        risks.push("项目包含 hooks 配置，可能在会话或工具调用时执行本地命令");
    }
    if workspace.join(".mcp.json").exists() {
        risks.push("项目包含 MCP 配置，可能启动本地 MCP server 进程");
    }
    risks
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn project_config_risks_detects_hooks_and_mcp() {
        let tmp = TempDir::new().expect("temp dir");
        let hooks_dir = tmp.path().join(".open-agent");
        std::fs::create_dir_all(&hooks_dir).expect("create hooks dir");
        std::fs::write(hooks_dir.join("hooks.json"), "{}").expect("write hooks");
        std::fs::write(tmp.path().join(".mcp.json"), "{}").expect("write mcp");

        let risks = project_config_risks(tmp.path());

        assert_eq!(risks.len(), 2);
        assert!(risks.iter().any(|risk| risk.contains("hooks")));
        assert!(risks.iter().any(|risk| risk.contains("MCP")));
    }

    #[test]
    fn project_config_risks_empty_for_plain_workspace() {
        let tmp = TempDir::new().expect("temp dir");

        let risks = project_config_risks(tmp.path());

        assert!(risks.is_empty());
    }
}
