//! 配置命令处理器。
//!
//! get_config（返回当前 AppConfig）、
//! update_config（校验并持久化配置到磁盘）。

use oa_core::config::file;
use oa_core::config::settings::AppConfig;
use tauri::State;
use tracing::info;

use crate::state::AppState;

/// 获取当前配置
#[tauri::command]
pub async fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    let config = state.config.read();
    Ok(config.clone())
}

/// 更新配置（校验并持久化）
#[tauri::command]
pub async fn update_config(state: State<'_, AppState>, config: AppConfig) -> Result<(), String> {
    // 持久化到磁盘
    file::save_config(&config).map_err(|e| e.to_string())?;

    // 更新内存中的配置
    *state.config.write() = config.clone();

    // 重建 LLM 客户端（API Key 或模型可能已变更）
    state.rebuild_llm_client();

    info!("配置已更新并保存");
    Ok(())
}
