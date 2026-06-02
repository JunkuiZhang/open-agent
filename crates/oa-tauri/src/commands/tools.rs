//! 工具命令处理器。
//!
//! list_available_tools（返回所有工具 schema 供 UI 展示）、
//! execute_tool（直接执行工具，用于调试）。

use std::path::PathBuf;

use oa_core::tools::ToolContext;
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

/// 直接执行指定工具（调试用）
#[tauri::command]
pub async fn execute_tool(
    state: State<'_, AppState>,
    name: String,
    args: Value,
) -> Result<Value, String> {
    let ws = state
        .workspace_path
        .read()
        .clone()
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let ctx = ToolContext {
        workspace_root: ws,
        timeout_ms: 30_000,
        dry_run: false,
        is_sub_agent: false,
    };
    let result = state.tool_registry.execute(&name, ctx, args).await;
    Ok(serde_json::json!({
        "content": result.content,
        "isError": result.is_error,
    }))
}
