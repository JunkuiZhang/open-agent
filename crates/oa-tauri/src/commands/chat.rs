//! 对话命令处理器。
//!
//! 核心命令：send_message（启动 Agent 循环）、cancel_generation、
//! get_conversation_history、list_conversations、delete_conversation、new_conversation。

use std::path::PathBuf;
use std::sync::Arc;

use crate::events::EVENT_ERROR;
use uuid::Uuid;

use oa_core::config::settings::{AgentConfig, ContextConfig, PermissionMode};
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
    permission_mode: Option<String>,
) -> Result<String, String> {
    cancel_current(state.inner());

    // ── Skills：先于对话创建处理 /help 和 /name 指令 ──
    // /help 不创建对话，直接返回帮助文本
    let (skill_list_text, resolved_message, skills_map) = {
        let skill_registry = state.skill_registry.read();
        let skill_list_text = skill_registry.list_for_prompt();
        let skills_map: std::collections::HashMap<String, String> = skill_registry
            .all_visible()
            .iter()
            .map(|s| (s.name.clone(), s.body.clone()))
            .collect();

        if let Some(skill_name) = message.strip_prefix('/') {
            let skill_name = skill_name.trim();
            if skill_name == "help" {
                return Ok(build_skill_help(&skill_registry));
            } else if let Some(skill) = skill_registry.find(skill_name) {
                info!("Skill 已激活（显式）：{}", skill_name);
                let injected = format!(
                    "[技能已激活：{}]\n\n{}\n\n---\n用户消息：\n{}",
                    skill.name, skill.body, message
                );
                (skill_list_text, injected, skills_map)
            } else {
                (skill_list_text, message, skills_map)
            }
        } else {
            (skill_list_text, message, skills_map)
        }
    };

    // 获取或创建对话
    let conv_id = conversation_id
        .and_then(|s| Uuid::try_parse(&s).ok())
        .unwrap_or_else(Uuid::new_v4);

    // 每次 send_message 都清空上次 Agent 运行的上下文文件列表
    if let Ok(mut files) = state.context_files.write() {
        files.clear();
    }

    let conversation_exists = {
        let store = state.conversation_store.read();
        store.get(conv_id).is_some()
    };

    if !conversation_exists {
        let title = truncate_for_title(&resolved_message, 30);
        state
            .conversation_store
            .write()
            .create(&title)
            .map_err(|e| e.to_string())?;
    } else {
        // 首次消息自动生成标题（替换默认的"新对话"）
        let mut store = state.conversation_store.write();
        if let Some(conv) = store.get_mut(conv_id) {
            if conv.title == "新对话" {
                conv.title = truncate_for_title(&resolved_message, 30);
                conv.updated_at = chrono::Utc::now();
            }
        }
    }

    // 追加用户消息
    state
        .conversation_store
        .write()
        .append_message(conv_id, Message::user(&resolved_message))
        .map_err(|e| e.to_string())?;

    // 收集所有需要的数据（在 spawn 之前）
    let llm_client = {
        let guard = state.llm_client.read();
        guard
            .clone()
            .ok_or_else(|| "LLM 客户端未配置，请先在设置中填写 API Key".to_string())?
    };
    let emitter = state.emitter.clone();

    // 获取对话绑定的工作空间（优先会话元数据 → 回退全局缓存）
    let workspace = {
        let store = state.conversation_store.read();
        store
            .get(conv_id)
            .and_then(|c| c.metadata.working_directory.clone().map(PathBuf::from))
    }
    .or_else(|| state.workspace_path.read().clone());
    let cwd = workspace.clone().unwrap_or_else(std::env::temp_dir);

    // 工具注册表：无 workspace 时由 AppState 提供不含 project_context 的版本
    let tool_registry = state.tool_registry_for_workspace(workspace.is_some());
    let conversation_store = state.conversation_store.clone();
    let cancellation = state.cancellation_token.clone();

    // 创建共享的取消令牌（引擎和外部取消共用同一个）
    let cancel_token = CancellationToken::new();
    *cancellation.write() = Some(cancel_token.clone());

    let (agent_config, context_config) = {
        let config = state.config.read();
        let agent_profile = config.active_agent();
        let model = config.active_model();

        // 解析权限模式（先计算，供 system prompt 和 AgentConfig 共用）
        let resolved_permission_mode = match permission_mode.as_deref() {
            Some("edit") => PermissionMode::Edit,
            Some("auto") => PermissionMode::Auto,
            Some("plan") => PermissionMode::Plan,
            _ => agent_profile.permission_mode.clone(),
        };

        let mut system_prompt = build_system_prompt(
            &agent_profile.system_prompt,
            workspace.as_deref(),
            &resolved_permission_mode,
            &model.name,
            &skill_list_text,
        );

        // Dream 记忆整合检查
        {
            let store = state.conversation_store.read();
            if let Some(ref ws) = workspace {
                let mem_dir = ws.join(".open-agent/memory");
                if let Some(_dir) =
                    oa_core::memory::dream::check_and_trigger(&mem_dir, &store, conv_id)
                {
                    system_prompt.push_str(
                        "\n\n<system-reminder>\n\
                         ## 记忆整合建议\n\n\
                         你已积累多个新会话，建议在适当时机运行记忆整合。\n\
                         1. 读取 MEMORY.md 索引和所有记忆文件\n\
                         2. 合并重复/相似的记忆\n\
                         3. 删除过时/错误的记忆（注意交叉引用）\n\
                         4. 更新 MEMORY.md 索引\n\
                         完成后将 `.consolidate-lock` 文件 touch 更新时间戳。\n\
                         在后台 agent 中执行以非阻塞方式完成。\n\
                         </system-reminder>",
                    );
                }
            }
        }

        // 回退模型：如果配置了多个模型，使用第二个作为 fallback
        let fallback_model = if config.models.len() > 1 {
            Some(config.models[1].id.clone())
        } else {
            None
        };

        let ac = AgentConfig {
            system_prompt,
            max_tool_rounds: agent_profile.max_tool_rounds,
            tool_timeout_ms: agent_profile.tool_timeout_ms,
            max_tokens: model.max_tokens,
            temperature: model.temperature,
            permission_mode: resolved_permission_mode,
            reasoning_effort: model.reasoning_effort.clone(),
            skills: skills_map,
            fallback_model,
            pre_plan_mode: None,
        };
        let cc = ContextConfig {
            window_size: model.context_window,
            compaction_strategy: config.context.compaction_strategy.clone(),
            keep_recent_messages: config.context.keep_recent_messages,
        };
        (ac, cc)
    };

    // 等待旧任务退出后再启动新任务（避免两个 Agent 同时运行）
    let old_task = state.active_task.write().take();
    if let Some(handle) = old_task {
        handle.await.ok();
    }

    // 后台运行 Agent 循环（使用共享取消令牌）
    let app_handle = app.clone();
    let msg = resolved_message.clone();
    let engine_cancel = cancel_token.clone();
    let active_task = state.active_task.clone();

    let approval_channel = state.pending_approval.clone();
    let question_channel = state.pending_question.clone();
    let plan_review_channel = state.pending_plan_review.clone();
    let context_files = state.context_files.clone();

    // 从 store 加载对话历史，使模型在后续消息中保持记忆
    let conv_history = {
        let store = state.conversation_store.read();
        store
            .get(conv_id)
            .map(|c| c.to_chat_messages())
            .unwrap_or_default()
    };

    let mcp_manager = state.mcp_manager.read().expect("mcp_manager lock").clone();
    let hook_dispatcher = Arc::new(
        state
            .hook_dispatcher
            .read()
            .expect("hook_dispatcher lock")
            .clone(),
    );

    // ── UserPromptSubmit hook ──
    {
        let ctx = oa_core::hooks::HookContext::for_message(
            oa_core::hooks::HookEvent::UserPromptSubmit,
            Some(&resolved_message),
            workspace.as_ref(),
        );
        hook_dispatcher.dispatch(&ctx, Some(&llm_client)).await;
    }

    // ── SessionStart hook ──
    {
        let ctx = oa_core::hooks::HookContext::for_message(
            oa_core::hooks::HookEvent::SessionStart,
            Some(&resolved_message),
            workspace.as_ref(),
        );
        hook_dispatcher.dispatch(&ctx, Some(&llm_client)).await;
    }

    let task_handle = tokio::spawn(async move {
        let mut engine = if conv_history.is_empty() {
            oa_core::agent::engine::AgentEngine::new(
                llm_client,
                tool_registry,
                agent_config,
                context_config,
                engine_cancel,
                cwd,
                approval_channel,
                question_channel,
                plan_review_channel,
                context_files,
                mcp_manager,
                hook_dispatcher,
                Some(conversation_store.clone()),
            )
        } else {
            oa_core::agent::engine::AgentEngine::with_conversation(
                llm_client,
                tool_registry,
                agent_config,
                context_config,
                conv_id,
                conv_history,
                engine_cancel,
                cwd,
                approval_channel,
                question_channel,
                plan_review_channel,
                context_files,
                mcp_manager,
                hook_dispatcher,
                Some(conversation_store.clone()),
            )
        };

        match engine
            .run(
                msg,
                emitter.clone() as std::sync::Arc<dyn oa_core::agent::engine::EventEmitter>,
            )
            .await
        {
            Ok(summary) => {
                info!(
                    "Agent 运行完成：{} 个工具调用，{} tokens，{}ms",
                    summary.tool_calls_count, summary.round_usage.total_tokens, summary.elapsed_ms
                );

                // 保存本轮新增的消息。使用已有消息数做偏移，加上边界保护防止压缩后丢失。
                let prev_count = {
                    let store = conversation_store.read();
                    store.get(conv_id).map(|c| c.message_count()).unwrap_or(0)
                };
                // 压缩后引擎历史可能比 store 短，偏移不能超过历史长度
                let skip = prev_count.min(engine.history().len().saturating_sub(1));
                let mut store = conversation_store.write();
                for m in engine.history().iter().skip(skip) {
                    if let Some(msg) = Message::from_chat_message(m) {
                        if msg.role() == "user" {
                            continue;
                        }
                        if let Err(e) = store.append_message(conv_id, msg) {
                            error!("保存历史消息失败：{e}");
                        }
                    }
                }
            }
            Err(oa_core::error::AgentError::Cancelled) => {
                info!("Agent 已被用户取消");
                // 取消是正常的用户操作，不发送错误事件
            }
            Err(e) => {
                error!("Agent 运行失败：{e}");
                let _ = app_handle.emit(
                    EVENT_ERROR,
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

        // 清除取消令牌和任务句柄
        *cancellation.write() = None;
        *active_task.write() = None;
    });

    // 存储任务句柄供后续取消/取消时等待
    *state.active_task.write() = Some(task_handle);

    Ok(conv_id.to_string())
}

/// 取消当前生成
#[tauri::command]
pub async fn cancel_generation(state: State<'_, AppState>) -> Result<(), String> {
    cancel_current(state.inner());
    // 等待旧任务退出（注意：锁守卫不能跨 await）
    let old_handle = state.active_task.write().take();
    drop(state); // 释放 State 引用
    if let Some(handle) = old_handle {
        handle.await.ok();
    }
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

    // 构建 tool_call_id → (tool_name, target) 的映射，用于工具消息补充元数据
    use std::collections::HashMap;
    let mut tool_info: HashMap<String, (String, String)> = HashMap::new();
    for m in &conv.messages {
        if let Message::Assistant { tool_calls, .. } = m {
            for tc in tool_calls {
                let args: serde_json::Value =
                    serde_json::from_str(&tc.function.arguments).unwrap_or_default();
                let target = args
                    .get("path")
                    .or_else(|| args.get("command"))
                    .or_else(|| args.get("pattern"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                tool_info.insert(tc.id.clone(), (tc.function.name.clone(), target));
            }
        }
    }

    let messages: Vec<_> = conv
        .messages
        .iter()
        .map(|m| {
            let mut json = serde_json::json!({
                "id": m.id().to_string(),
                "role": m.role(),
                "content": m.content(),
                "timestamp": 0_i64,
            });
            match m {
                Message::Assistant {
                    tool_calls,
                    reasoning_content,
                    ..
                } => {
                    if !tool_calls.is_empty() {
                        let tc_json: Vec<_> = tool_calls
                            .iter()
                            .map(|tc| {
                                serde_json::json!({
                                    "id": tc.id,
                                    "name": tc.function.name,
                                    "arguments": serde_json::from_str::<serde_json::Value>(
                                        &tc.function.arguments,
                                    )
                                    .unwrap_or_default(),
                                    "status": "success",
                                })
                            })
                            .collect();
                        json["toolCalls"] = serde_json::json!(tc_json);
                    }
                    if let Some(rc) = reasoning_content {
                        json["reasoningContent"] = serde_json::json!(rc);
                    }
                }
                Message::Tool {
                    tool_call_id,
                    is_error,
                    ..
                } => {
                    json["toolCallId"] = serde_json::json!(tool_call_id);
                    json["isError"] = serde_json::json!(is_error);
                    json["toolStatus"] =
                        serde_json::json!(if *is_error { "error" } else { "success" });
                    if let Some((name, target)) = tool_info.get(tool_call_id) {
                        json["toolName"] = serde_json::json!(name);
                        json["toolTarget"] = serde_json::json!(target);
                    }
                }
                _ => {}
            }
            json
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
    *state.workspace_path.write() = None;
    state
        .emitter
        .emit_event("workspace:changed", serde_json::json!({ "path": null }));
    // 清空上一对话的上下文文件列表
    if let Ok(mut files) = state.context_files.write() {
        files.clear();
    }
    let mut store = state.conversation_store.write();
    let conv = store.create("新对话").map_err(|e| e.to_string())?;
    Ok(conv.id.to_string())
}

/// 重命名对话
#[tauri::command]
pub async fn rename_conversation(
    state: State<'_, AppState>,
    conversation_id: String,
    title: String,
) -> Result<(), String> {
    let conv_id = Uuid::try_parse(&conversation_id).map_err(|e| e.to_string())?;
    let mut store = state.conversation_store.write();
    let conv = store.get_mut(conv_id).ok_or("对话不存在")?;
    conv.title = title;
    conv.updated_at = chrono::Utc::now();
    Ok(())
}

/// 取消当前正在运行的生成
fn cancel_current(state: &AppState) {
    if let Some(token) = state.cancellation_token.read().as_ref() {
        token.cancel();
        info!("已取消当前生成");
    }
}

/// 按字符数安全截断（避免 UTF-8 多字节字符中间截断导致 panic）
fn truncate_for_title(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        format!("{}...", s.chars().take(max_chars).collect::<String>())
    }
}

fn inject_date(prompt: &mut String) {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    prompt.push_str(&format!("\n\n当前日期：{today}"));
}

fn inject_project_docs(prompt: &mut String, workspace: &std::path::Path) {
    for doc_name in &["CLAUDE.md", "AGENTS.md"] {
        let doc_path = workspace.join(doc_name);
        if doc_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&doc_path) {
                prompt.push_str(&format!(
                    "\n\n<project_instructions>\n{content}\n</project_instructions>"
                ));
                info!("已注入项目文档：{}", doc_path.display());
            }
        }
    }
}

fn inject_project_context(prompt: &mut String, workspace: &std::path::Path) {
    let ctx = oa_core::project::context::build_context(workspace);
    if !prompt.is_empty() {
        prompt.push_str("\n\n");
    }
    prompt.push_str(&ctx.context_text);
    info!("已注入项目上下文：{}", workspace.display());
}

fn inject_no_project_hint(prompt: &mut String) {
    prompt.push_str("\n\n");
    prompt.push_str(
        "当前未打开任何项目。如果用户需要代码相关的帮助，请建议用户使用 /open-project 命令选择项目文件夹。",
    );
}

fn inject_platform_info(prompt: &mut String) {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let shell = if cfg!(windows) {
        "PowerShell"
    } else {
        "sh (POSIX)"
    };

    prompt.push_str(&format!(
        "\n\n<env>\nPlatform: {os}\nArchitecture: {arch}\nShell: {shell}\n</env>"
    ));
}

fn inject_memory_index(prompt: &mut String, mem_dir: &std::path::Path, label: &str) {
    let entries = oa_core::memory::load_memories(mem_dir);
    if entries.is_empty() {
        return;
    }

    let index = oa_core::memory::build_memory_index(&entries);
    let truncated = oa_core::memory::truncate_index(&index);
    prompt.push_str(&format!("\n\n## 记忆索引（{label}）\n\n{truncated}"));
    tracing::debug!("已注入记忆索引（{label}）");
}

/// 构建系统提示词：基础提示 + 日期 + 平台信息 + 项目文档 + 工作空间上下文 + Skills
///
/// 使用 SystemPromptBuilder 实现分层缓存（借鉴 cc-haha systemPromptSections）：
/// - GlobalCache sections：基础提示词、平台信息、记忆说明、署名格式（进程级缓存）
/// - SessionCache sections：项目上下文、计划文件、记忆索引（/clear 时失效）
/// - NoCache sections：当前日期（每天变化）
fn build_system_prompt(
    base_prompt: &str,
    workspace: Option<&std::path::Path>,
    permission_mode: &oa_core::config::settings::PermissionMode,
    model_name: &str,
    skill_list: &str,
) -> String {
    use oa_core::prompts::builder::SystemPromptBuilder;
    use oa_core::prompts::section::PromptSection;

    let bp = base_prompt.to_string();
    let pm = permission_mode.clone();
    let mn = model_name.to_string();
    let sl = skill_list.to_string();
    let ws_owned = std::sync::Arc::new(workspace.map(|p| p.to_path_buf()));

    let mut builder = SystemPromptBuilder::new();

    // ── GlobalCache: 静态内容，进程生命周期内不变 ──
    builder.add(PromptSection::global_cached_sync(
        "core_prompt",
        move || bp.clone(),
    ));

    // Plan 模式指令（静态，仅权限模式相关）
    if pm == PermissionMode::Plan {
        let ws = ws_owned.clone();
        builder.add(PromptSection::global_cached_sync(
            "plan_mode_instructions",
            move || {
                let mut text = oa_core::prompts::PLAN_PROMPT.to_string();
                if let Some(ref ws) = *ws {
                    let plan_path = ws.join(oa_core::prompts::PLAN_FILENAME);
                    let exists = plan_path.exists();
                    text.push_str(&format!(
                        "\n- 计划文件路径：{}\n- 计划文件{}存在",
                        plan_path.display(),
                        if exists { "" } else { "不" }
                    ));
                }
                text
            },
        ));
    }

    // 平台信息（编译时常量，全局缓存）
    builder.add(PromptSection::global_cached_sync("platform_info", || {
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;
        let shell = if cfg!(windows) {
            "PowerShell"
        } else {
            "sh (POSIX)"
        };
        format!("\n\n<env>\nPlatform: {os}\nArchitecture: {arch}\nShell: {shell}\n</env>")
    }));

    // 记忆系统使用说明（静态文本，全局缓存）
    builder.add(PromptSection::global_cached_sync(
        "memory_instructions",
        || format!("\n\n{}", oa_core::prompts::MEMORY_PROMPT),
    ));

    // Skills 列表（session 级，用户可能热加载 skill）
    builder.add(PromptSection::session_cached_sync("skills", move || {
        if sl.is_empty() {
            String::new()
        } else {
            format!(
                "\n\n## 可用技能 (Skills)\n\n用户已定义以下可调用技能。\
使用方式：用户输入 /<name> 显式调用，或当用户意图匹配某个技能的描述时，主动建议用户使用。\n\n{sl}"
            )
        }
    }));

    // Git 提交署名（仅依赖 model_name，全局缓存）
    builder.add(PromptSection::global_cached_sync(
        "git_coauthor",
        move || {
            let coauthor = format!("Co-Authored-By: Open-Agent ({mn}) <noreply@open-agent.dev>");
            format!(
                "\n\n# Git 提交署名\n\
             创建 git commit 时，在提交信息的末尾附加以下署名行：\n\
             {coauthor}\n\
             示例：git commit -m \"$(cat <<'EOF'\n\
             简短标题\n\n\
             详细说明。\n\n\
             {coauthor}\n\
             EOF\n\
             )\""
            )
        },
    ));

    // ── NoCache: 当前日期（每天变化）──
    builder.add(PromptSection::sync(
        "current_date",
        oa_core::prompts::section::CacheStrategy::NoCache,
        || {
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            format!("\n\n当前日期：{today}")
        },
    ));

    // ── SessionCache: 项目相关，工作区切换或 /clear 时失效 ──
    let ws_for_project = ws_owned.clone();
    builder.add(PromptSection::new(
        "project_context",
        oa_core::prompts::section::CacheStrategy::SessionCache,
        {
            move || {
                let ws = ws_for_project.clone();
                Box::pin(async move {
                    match ws.as_ref() {
                        Some(ws_path) if ws_path.exists() => {
                            let mut text = String::new();
                            inject_project_docs(&mut text, ws_path);
                            inject_project_context(&mut text, ws_path);

                            let plan_path = ws_path.join(oa_core::prompts::PLAN_FILENAME);
                            if plan_path.exists() {
                                if let Ok(content) = std::fs::read_to_string(&plan_path) {
                                    text.push_str(&format!("\n\n<plan>\n{content}\n</plan>"));
                                }
                            }

                            inject_memory_index(
                                &mut text,
                                &ws_path.join(".open-agent/memory"),
                                "项目级",
                            );

                            text
                        }
                        _ => {
                            let mut text = String::new();
                            inject_no_project_hint(&mut text);
                            text
                        }
                    }
                })
                    as std::pin::Pin<Box<dyn std::future::Future<Output = String> + Send>>
            }
        },
    ));

    // 注入记忆索引（用户级 — 始终注入，不依赖 workspace）
    builder.add(PromptSection::session_cached_sync(
        "user_memory_index",
        || {
            let mut text = String::new();
            if let Some(home) = oa_core::home_dir() {
                inject_memory_index(&mut text, &home.join(".open-agent/memory"), "用户级");
            }
            text
        },
    ));

    // 使用 block_on 同步构建（Tauri command 已经是 async，但这里出于简单性我们使用同步解析）
    // 所有 section 都是同步计算（sync 或 session_cached_sync），所以可以安全 block_on
    tokio::runtime::Handle::try_current()
        .map(|rt| rt.block_on(builder.build()))
        .unwrap_or_else(|_| {
            // fallback: 如果没有 tokio runtime，使用原有的简单拼接方式
            let mut prompt = base_prompt.to_string();
            inject_date(&mut prompt);
            inject_platform_info(&mut prompt);
            prompt.push_str("\n\n");
            prompt.push_str(oa_core::prompts::MEMORY_PROMPT);
            if !skill_list.is_empty() {
                prompt.push_str(&format!("\n\n## 可用技能 (Skills)\n\n{}", skill_list));
            }
            match workspace {
                Some(ws) if ws.exists() => {
                    inject_project_docs(&mut prompt, ws);
                    inject_project_context(&mut prompt, ws);
                }
                _ => inject_no_project_hint(&mut prompt),
            }
            prompt
        })
}

/// 批准当前待处理的工具调用
#[tauri::command]
pub async fn approve_tool(
    state: State<'_, AppState>,
    switch_to_auto: Option<bool>,
) -> Result<(), String> {
    use oa_core::agent::approval::ApprovalAction;
    let action = if switch_to_auto.unwrap_or(false) {
        ApprovalAction::ApproveAndSwitchToAuto
    } else {
        ApprovalAction::Approve
    };
    if let Some(sender) = state.pending_approval.lock().take() {
        sender
            .send(action)
            .map_err(|_| "审批通道已关闭".to_string())
    } else {
        Err("没有待处理的工具审批".to_string())
    }
}

/// 拒绝当前待处理的工具调用
#[tauri::command]
pub async fn deny_tool(state: State<'_, AppState>) -> Result<(), String> {
    use oa_core::agent::approval::ApprovalAction;
    if let Some(sender) = state.pending_approval.lock().take() {
        sender
            .send(ApprovalAction::Deny)
            .map_err(|_| "审批通道已关闭".to_string())
    } else {
        Err("没有待处理的工具审批".to_string())
    }
}

/// 回答模型提出的问题
#[tauri::command]
pub async fn answer_question(
    state: State<'_, AppState>,
    answer: serde_json::Value,
) -> Result<(), String> {
    if let Some(sender) = state.pending_question.lock().take() {
        sender
            .send(answer)
            .map_err(|_| "提问通道已关闭".to_string())
    } else {
        Err("没有待处理的提问".to_string())
    }
}

/// 审查计划反馈（批准/修改/拒绝）
#[tauri::command]
pub async fn review_plan(
    state: State<'_, AppState>,
    feedback: serde_json::Value,
) -> Result<(), String> {
    if let Some(sender) = state.pending_plan_review.lock().take() {
        sender
            .send(feedback)
            .map_err(|_| "审查通道已关闭".to_string())
    } else {
        Err("没有待处理的计划审查".to_string())
    }
}

/// 获取当前 Agent 上下文中的文件列表（已读/已修改）
#[tauri::command]
pub async fn get_active_context(
    state: State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, String> {
    let files = state.context_files.read().map_err(|e| e.to_string())?;
    let result: Vec<_> = files
        .iter()
        .map(|f| {
            serde_json::json!({
                "path": f.path,
                "tokenEstimate": f.token_estimate,
                "status": f.status,
            })
        })
        .collect();
    Ok(result)
}

/// 基于历史消息创建对话分支
#[tauri::command]
pub async fn branch_conversation(
    state: State<'_, AppState>,
    original_id: String,
    message_index: usize,
) -> Result<serde_json::Value, String> {
    let original = Uuid::try_parse(&original_id).map_err(|e| e.to_string())?;
    let mut store = state.conversation_store.write();
    let branch = store
        .branch(original, message_index)
        .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "conversationId": branch.id.to_string(),
        "title": branch.title,
    }))
}

/// 读取计划文件内容（Plan 模式下前端展示用）
#[tauri::command]
pub async fn read_plan_file(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let ws = state.workspace_path.read().clone();
    let Some(ws) = ws else {
        return Ok(None);
    };
    let plan_path = ws.join(oa_core::prompts::PLAN_FILENAME);
    if !plan_path.exists() {
        return Ok(None);
    }
    std::fs::read_to_string(&plan_path)
        .map(Some)
        .map_err(|e| format!("读取计划文件失败：{e}"))
}

/// 读取任务列表（Tasks 面板展示用）
#[tauri::command]
pub async fn get_tasks(
    state: State<'_, AppState>,
    conversation_id: Option<String>,
) -> Result<Vec<oa_core::tools::Task>, String> {
    // 优先使用对话绑定的工作空间，回退到全局缓存（与 get_workspace 一致）
    let ws = if let Some(ref id_str) = conversation_id {
        if let Ok(conv_id) = uuid::Uuid::try_parse(id_str) {
            let store = state.conversation_store.read();
            store
                .get(conv_id)
                .and_then(|c| c.metadata.working_directory.clone().map(PathBuf::from))
        } else {
            None
        }
    } else {
        None
    }
    .or_else(|| state.workspace_path.read().clone());

    let Some(ws) = ws else {
        return Ok(Vec::new());
    };
    oa_core::tools::load_tasks(&ws)
}

/// 列出所有可用 Skills
#[tauri::command]
pub async fn list_skills(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let registry = state.skill_registry.read();
    Ok(registry
        .all_visible()
        .iter()
        .map(|s| {
            serde_json::json!({
                "name": s.name,
                "description": s.description,
                "allowedTools": s.allowed_tools,
                "model": s.model,
                "sourcePath": s.source_path.as_ref().map(|p| p.display().to_string()),
            })
        })
        .collect())
}

/// 生成 /help 文本
fn build_skill_help(registry: &oa_core::skills::SkillRegistry) -> String {
    let visible = registry.all_visible();
    if visible.is_empty() {
        return "当前没有可用的技能 (skills)。\n\n\
在 .open-agent/skills/ 目录下创建 .md 文件来定义技能。\
格式参见 docs/SKILLS_DESIGN.md。"
            .to_string();
    }

    let mut lines = vec!["## 可用技能 (Skills)\n".to_string()];
    for skill in &visible {
        lines.push(format!("- `{}` — {}", skill.name, skill.description));
    }
    lines.push("\n输入 `/<name>` 来调用技能。".to_string());
    lines.join("\n")
}
