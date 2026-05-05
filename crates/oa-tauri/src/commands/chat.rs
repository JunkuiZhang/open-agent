//! 对话命令处理器。
//!
//! 核心命令：send_message（启动 Agent 循环）、cancel_generation、
//! get_conversation_history、list_conversations、delete_conversation、new_conversation。

use std::sync::Arc;

use uuid::Uuid;

use oa_core::config::settings::{AgentConfig, ContextConfig};
use oa_core::conversation::message::Message;
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;
use tracing::{error, info};

use crate::state::AppState;

/// 发送消息并启动 Agent 循环
#[tauri::command]
pub async fn send_message(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    message: String,
) -> Result<String, String> {
    cancel_current(state.inner());

    // 获取或创建对话
    let conv_id = conversation_id
        .and_then(|s| Uuid::try_parse(&s).ok())
        .unwrap_or_else(Uuid::new_v4);

    let conversation_exists = {
        let store = state.conversation_store.read();
        store.get(conv_id).is_some()
    };

    if !conversation_exists {
        let title = if message.len() <= 30 {
            message.clone()
        } else {
            format!("{}...", &message[..30])
        };
        state
            .conversation_store
            .write()
            .create(&title)
            .map_err(|e| e.to_string())?;
    }

    // 追加用户消息
    state
        .conversation_store
        .write()
        .append_message(conv_id, Message::user(&message))
        .map_err(|e| e.to_string())?;

    // 收集所有需要的数据（在 spawn 之前）
    let llm_client = {
        let guard = state.llm_client.read();
        guard
            .clone()
            .ok_or_else(|| "LLM 客户端未配置，请先在设置中填写 API Key".to_string())?
    };
    let emitter = state.emitter.clone();

    // 获取工作空间路径
    let workspace = state.workspace_path.read().clone();

    // 根据工作空间创建工具注册表
    let cwd = workspace.clone().unwrap_or_else(|| {
        std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
    });
    let mut tool_registry = oa_core::tools::ToolRegistry::new();
    tool_registry.register(oa_core::tools::read_file::ReadFileTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::write_file::WriteFileTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::edit_file::EditFileTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::list_dir::ListDirTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::bash::BashTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::grep::GrepTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::glob::GlobTool::new(cwd.clone()));
    tool_registry.register(oa_core::tools::project_context::ProjectContextTool::new(
        cwd,
    ));
    let tool_registry = Arc::new(tool_registry);
    let conversation_store = state.conversation_store.clone();
    let cancellation = state.cancellation_token.clone();

    // 创建共享的取消令牌（引擎和外部取消共用同一个）
    let cancel_token = CancellationToken::new();
    *cancellation.write() = Some(cancel_token.clone());

    let (agent_config, context_config) = {
        let config = state.config.read();
        let mut system_prompt = config.agent.system_prompt.clone();

        // 注入工作空间上下文
        if let Some(ref ws_path) = workspace {
            if ws_path.exists() {
                let ctx = oa_core::project::context::build_context(ws_path);
                if !system_prompt.is_empty() {
                    system_prompt.push_str("\n\n");
                }
                system_prompt.push_str(&ctx.context_text);
                info!("已注入项目上下文：{}", ws_path.display());
            }
        }

        let ac = AgentConfig {
            system_prompt,
            max_tool_rounds: config.agent.max_tool_rounds,
            tool_timeout_ms: config.agent.tool_timeout_ms,
        };
        let cc = ContextConfig {
            window_size: config.context.window_size,
            compaction_strategy: config.context.compaction_strategy.clone(),
            keep_recent_messages: config.context.keep_recent_messages,
        };
        (ac, cc)
    };

    // 后台运行 Agent 循环（使用共享取消令牌）
    let app_handle = app.clone();
    let msg = message.clone();
    let engine_cancel = cancel_token.clone();

    tokio::spawn(async move {
        let mut engine = oa_core::agent::engine::AgentEngine::new(
            llm_client,
            tool_registry,
            agent_config,
            context_config,
            engine_cancel,
        );

        match engine.run(msg, emitter.as_ref()).await {
            Ok(summary) => {
                info!(
                    "Agent 运行完成：{} 个工具调用，{} tokens，{}ms",
                    summary.tool_calls_count, summary.total_usage.total_tokens, summary.elapsed_ms
                );

                if let Err(e) = conversation_store
                    .write()
                    .append_message(conv_id, Message::assistant_text(&summary.final_message))
                {
                    error!("保存助手消息失败：{e}");
                }
            }
            Err(oa_core::error::AgentError::Cancelled) => {
                info!("Agent 已被用户取消");
                // 取消是正常的用户操作，不发送错误事件
            }
            Err(e) => {
                error!("Agent 运行失败：{e}");
                let _ = app_handle.emit(
                    "agent:error",
                    serde_json::json!({
                        "message": format!("{e}"),
                        "code": "agent_error",
                        "recoverable": matches!(
                            e,
                            oa_core::error::AgentError::Llm(
                                oa_core::error::LlmError::RateLimited { .. }
                            )
                        ),
                    }),
                );
            }
        }

        // 清除取消令牌
        *cancellation.write() = None;
    });

    Ok(conv_id.to_string())
}

/// 取消当前生成
#[tauri::command]
pub async fn cancel_generation(state: State<'_, AppState>) -> Result<(), String> {
    cancel_current(state.inner());
    Ok(())
}

/// 获取对话历史
#[tauri::command]
pub async fn get_conversation_history(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<serde_json::Value>, String> {
    let conv_id = Uuid::try_parse(&conversation_id).map_err(|e| e.to_string())?;

    let store = state.conversation_store.read();
    let conv = store.get(conv_id).ok_or("对话不存在")?;

    let messages: Vec<_> = conv
        .messages
        .iter()
        .map(|m| {
            serde_json::json!({
                "id": Uuid::new_v4().to_string(),
                "role": m.role(),
                "content": m.content(),
            })
        })
        .collect();

    Ok(messages)
}

/// 列出所有对话
#[tauri::command]
pub async fn list_conversations(
    state: State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, String> {
    let store = state.conversation_store.read();
    let summaries = store.list_summaries();

    let result: Vec<_> = summaries
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": s.id.to_string(),
                "title": s.title,
                "createdAt": s.created_at.to_rfc3339(),
                "updatedAt": s.updated_at.to_rfc3339(),
                "messageCount": s.message_count,
            })
        })
        .collect();

    Ok(result)
}

/// 删除对话
#[tauri::command]
pub async fn delete_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<(), String> {
    let conv_id = Uuid::try_parse(&conversation_id).map_err(|e| e.to_string())?;
    state
        .conversation_store
        .write()
        .delete(conv_id)
        .map_err(|e| e.to_string())
}

/// 创建新对话
#[tauri::command]
pub async fn new_conversation(state: State<'_, AppState>) -> Result<String, String> {
    let mut store = state.conversation_store.write();
    let conv = store.create("新对话").map_err(|e| e.to_string())?;
    Ok(conv.id.to_string())
}

/// 取消当前正在运行的生成
fn cancel_current(state: &AppState) {
    if let Some(token) = state.cancellation_token.read().as_ref() {
        token.cancel();
        info!("已取消当前生成");
    }
}
