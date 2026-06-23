//! 工具命令处理器。
//!
//! list_available_tools（返回所有工具 schema 供 UI 展示）。

use serde_json::Value;
use tauri::State;

use crate::state::AppState;

/// 列出所有可用工具及其 schema
#[tauri::command]
pub async fn list_available_tools(state: State<'_, AppState>) -> Result<Vec<Value>, String> {
    let tools = state.tool_registry.all_definitions();
    let result: Vec<_> = tools
        .iter()
        .map(|td| {
            serde_json::json!({
                "type": "function",
                "function": {
                    "name": td.function.name,
                    "description": td.function.description,
                    "parameters": td.function.parameters,
                }
            })
        })
        .collect();

    Ok(result)
}
