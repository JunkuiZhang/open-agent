//! Tauri 管理状态。
//!
//! AppState 结构体被 Tauri 管理并注入到命令处理器中。
//! 包含对话存储、配置、工具注册表、LLM 客户端和取消令牌。
use crate::events::*;

use std::path::PathBuf;
use std::sync::Arc;

use oa_core::agent::engine::{ContextFileEntry, EventEmitter};
use oa_core::config::settings::AppConfig;
use oa_core::conversation::store::ConversationStore;
use oa_core::hooks::HookDispatcher;
use oa_core::llm::client::LlmClient;
use oa_core::mcp::McpManager;
use oa_core::skills::SkillRegistry;
use oa_core::tools::ToolRegistry;
use parking_lot::RwLock;
use tauri::Emitter;
use tokio_util::sync::CancellationToken;
use tracing::info;

/// Tauri 应用全局状态
pub struct AppState {
    /// 对话存储
    pub conversation_store: Arc<RwLock<ConversationStore>>,
    /// 应用配置
    pub config: Arc<RwLock<AppConfig>>,
    /// 工具注册表
    pub tool_registry: Arc<ToolRegistry>,
    /// LLM 客户端（可动态重建）
    pub llm_client: Arc<RwLock<Option<Arc<LlmClient>>>>,
    /// 当前取消令牌
    pub cancellation_token: Arc<RwLock<Option<CancellationToken>>>,
    /// 事件发射器
    pub emitter: Arc<TauriEventEmitter>,
    /// 当前工作空间路径
    pub workspace_path: Arc<RwLock<Option<PathBuf>>>,
    /// 当前活跃的 Agent 任务句柄（用于等待旧任务退出）
    pub active_task: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
    /// 待处理的工具审批通道（engine 等待，前端通过 Tauri 命令响应）
    /// "deny"=拒绝, "approve"=批准, "approve_auto"=批准并切到 Auto
    pub pending_approval: Arc<
        parking_lot::Mutex<
            Option<tokio::sync::oneshot::Sender<oa_core::agent::approval::ApprovalAction>>,
        >,
    >,
    /// Agent 已读/已修改的文件列表（engine 写入，get_active_context 命令读取）
    pub context_files: Arc<std::sync::RwLock<Vec<ContextFileEntry>>>,
    /// 待处理的用户提问通道（engine 等待，前端通过 Tauri 命令响应）
    pub pending_question:
        Arc<parking_lot::Mutex<Option<tokio::sync::oneshot::Sender<serde_json::Value>>>>,
    /// 待处理的计划审查通道（plan_write 后等待用户反馈）
    pub pending_plan_review:
        Arc<parking_lot::Mutex<Option<tokio::sync::oneshot::Sender<serde_json::Value>>>>,
    /// Skills 注册表（随工作空间切换更新）
    pub skill_registry: Arc<RwLock<SkillRegistry>>,
    /// MCP 连接管理器（None = 未配置或未连接任何 server）
    pub mcp_manager: Arc<std::sync::RwLock<Option<Arc<McpManager>>>>,
    /// Hook 分发器（workspace 切换时重建）
    pub hook_dispatcher: Arc<std::sync::RwLock<HookDispatcher>>,
}

impl AppState {
    /// 初始化应用状态
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        // 加载配置（反序列化时自动迁移旧格式）
        let config = oa_core::config::file::load_config().unwrap_or_default();

        // 初始化对话存储（从磁盘恢复已有对话）
        let data_dir = oa_core::config::file::data_dir();
        let mut conversation_store = ConversationStore::new(data_dir);
        if let Err(e) = conversation_store.load_all() {
            tracing::warn!("从磁盘加载对话失败：{e}");
        }

        // 恢复上次的工作空间
        let workspace_path = crate::commands::workspace::load_persisted_workspace();
        if workspace_path.is_some() {
            info!("已恢复工作空间");
        }

        // 加载 Skills（项目级 + 用户级）
        let skill_registry = load_skills(workspace_path.as_deref());

        // 构建 Hook 分发器（仅全局配置，项目级在 workspace 加载时合并）
        let hook_dispatcher = {
            let mut hooks = config.hooks.clone();
            if let Some(ref ws) = workspace_path {
                if let Some(proj) = oa_core::hooks::load_project_hooks(ws) {
                    hooks.merge(&proj);
                }
            }
            Arc::new(std::sync::RwLock::new(HookDispatcher::from_config(&hooks)))
        };

        // 初始化全局工具注册表（工具无状态，workspace 通过 ToolContext 注入）
        let tool_registry = Arc::new(ToolRegistry::with_all_tools());

        // 构建 LLM 客户端（使用活跃模型配置）
        let model = config.active_model();
        let llm_client = if model.has_api_key() {
            let client = LlmClient::new(model.api_key_secret(), &model.base_url, &model.model);
            Some(Arc::new(client))
        } else {
            None
        };

        info!(
            "AppState 初始化完成。LLM 客户端：{}",
            if llm_client.is_some() {
                "已配置"
            } else {
                "待配置（请设置 API Key）"
            }
        );

        Ok(Self {
            conversation_store: Arc::new(RwLock::new(conversation_store)),
            config: Arc::new(RwLock::new(config)),
            tool_registry,
            llm_client: Arc::new(RwLock::new(llm_client)),
            cancellation_token: Arc::new(RwLock::new(None)),
            emitter: Arc::new(TauriEventEmitter::new()),
            workspace_path: Arc::new(RwLock::new(workspace_path)),
            active_task: Arc::new(RwLock::new(None)),
            pending_approval: Arc::new(parking_lot::Mutex::new(None)),
            context_files: Arc::new(std::sync::RwLock::new(Vec::new())),
            pending_question: Arc::new(parking_lot::Mutex::new(None)),
            pending_plan_review: Arc::new(parking_lot::Mutex::new(None)),
            skill_registry: Arc::new(RwLock::new(skill_registry)),
            mcp_manager: Arc::new(std::sync::RwLock::new(None)),
            hook_dispatcher,
        })
    }

    /// 获取适合当前工作空间状态的工具注册表
    ///
    /// 有 workspace：全部 8 个工具（含 get_project_context）
    /// 无 workspace：7 个基础工具（不含 get_project_context）
    pub fn tool_registry_for_workspace(&self, has_workspace: bool) -> Arc<ToolRegistry> {
        if has_workspace {
            return self.tool_registry.clone();
        }
        Arc::new(ToolRegistry::with_basic_tools())
    }

    /// 重建 LLM 客户端（配置变更时调用）
    pub fn rebuild_llm_client(&self) {
        let config = self.config.read();
        let model = config.active_model();
        if model.has_api_key() {
            let client = LlmClient::new(model.api_key_secret(), &model.base_url, &model.model);
            *self.llm_client.write() = Some(Arc::new(client));
            info!("LLM 客户端已重建：{}", model.model);
        }
    }

    /// 重新加载 Skills（工作空间变更时调用）
    pub fn reload_skills(&self, workspace: Option<&std::path::Path>) {
        let registry = load_skills(workspace);
        let count = registry.count();
        *self.skill_registry.write() = registry;
        info!("Skills 已重新加载，共 {count} 个");
    }

    /// 重新加载 Hooks（合并项目级配置）
    pub fn reload_hooks(&self, workspace: Option<&std::path::Path>) {
        let config = self.config.read();
        let mut hooks = config.hooks.clone();
        if let Some(ws) = workspace {
            if let Some(proj) = oa_core::hooks::load_project_hooks(ws) {
                hooks.merge(&proj);
            }
        }
        *self.hook_dispatcher.write().expect("hook_dispatcher lock") =
            HookDispatcher::from_config(&hooks);
        info!("Hooks 已重新加载");
    }
}

/// 加载 Skills：项目级 → 用户级（项目级覆盖用户级同名 skill）
fn load_skills(workspace: Option<&std::path::Path>) -> SkillRegistry {
    use std::path::Path;
    let mut registry = SkillRegistry::new();
    registry.load_builtin();

    // 用户级 skills（~/.open-agent/skills/）
    if let Some(home) = oa_core::home_dir() {
        let user_skills = home.join(".open-agent").join("skills");
        if user_skills.is_dir() {
            let n = registry.load_from_dir(&user_skills);
            if n > 0 {
                info!("从用户目录加载了 {n} 个 skill：{}", user_skills.display());
            }
        }
    }

    // 项目级 skills（.open-agent/skills/），后加载以覆盖用户级
    if let Some(ws) = workspace {
        let proj_skills = Path::new(ws).join(".open-agent").join("skills");
        if proj_skills.is_dir() {
            let n = registry.load_from_dir(&proj_skills);
            if n > 0 {
                info!("从项目加载了 {n} 个 skill：{}", proj_skills.display());
            }
        }
    }

    registry
}

/// 通过 Tauri AppHandle 发射事件的 EventEmitter 实现
pub struct TauriEventEmitter {
    /// 延迟绑定的 AppHandle（初始化时设置）
    app_handle: parking_lot::Mutex<Option<tauri::AppHandle>>,
}

impl TauriEventEmitter {
    pub fn new() -> Self {
        Self {
            app_handle: parking_lot::Mutex::new(None),
        }
    }

    /// 设置 AppHandle（在 Tauri 应用初始化时调用）
    pub fn set_app_handle(&self, handle: tauri::AppHandle) {
        *self.app_handle.lock() = Some(handle);
    }

    fn emit<T: serde::Serialize + Clone>(&self, event: &str, payload: T) {
        if let Some(ref handle) = *self.app_handle.lock() {
            let _ = handle.emit(event, payload);
        }
    }

    /// 公开的事件发射方法（供外部模块使用）
    pub fn emit_event(&self, event: &str, payload: serde_json::Value) {
        self.emit(event, payload);
    }
}

impl EventEmitter for TauriEventEmitter {
    fn emit(&self, event: oa_core::agent::engine::AgentEvent<'_>) {
        use oa_core::agent::engine::AgentEvent;

        let (event_name, payload) = match event {
            AgentEvent::Thinking {
                request_id,
                message_count,
                tool_count,
            } => (
                EVENT_THINKING,
                serde_json::json!({
                    "requestId": request_id,
                    "messageCount": message_count,
                    "toolCount": tool_count,
                }),
            ),
            AgentEvent::Reasoning(delta) => {
                (EVENT_REASONING, serde_json::json!({ "delta": delta }))
            }
            AgentEvent::Token(delta) => (EVENT_TOKEN, serde_json::json!({ "delta": delta })),
            AgentEvent::ToolCall {
                id,
                name,
                arguments,
            } => (
                EVENT_TOOL_CALL,
                serde_json::json!({ "id": id, "name": name, "arguments": arguments }),
            ),
            AgentEvent::ToolResult {
                id,
                name,
                content,
                is_error,
                duration_ms,
            } => (
                EVENT_TOOL_RESULT,
                serde_json::json!({
                    "id": id,
                    "name": name,
                    "content": content,
                    "isError": is_error,
                    "durationMs": duration_ms,
                }),
            ),
            AgentEvent::Message {
                content,
                usage,
                file_changes,
            } => (
                EVENT_MESSAGE,
                serde_json::json!({
                    "role": "assistant",
                    "content": content,
                    "usage": usage,
                    "fileChanges": file_changes,
                }),
            ),
            AgentEvent::Done(summary) => (
                EVENT_DONE,
                serde_json::json!({
                    "conversationId": summary.conversation_id.to_string(),
                    "usage": summary.round_usage,
                    "contextTokens": summary.context_tokens,
                    "contextWindow": summary.context_window_size,
                    "breakdown": {
                        "systemPrompt": summary.token_breakdown.system_prompt,
                        "tools": summary.token_breakdown.tools,
                        "messages": summary.token_breakdown.messages,
                    },
                    "metrics": {
                        "toolSuccessCount": summary.metrics.tool_success_count,
                        "toolErrorCount": summary.metrics.tool_error_count,
                        "compactionCount": summary.metrics.compaction_count,
                        "errorType": summary.metrics.error_type,
                    },
                }),
            ),
            AgentEvent::Error {
                message,
                code,
                recoverable,
            } => (
                EVENT_ERROR,
                serde_json::json!({ "message": message, "code": code, "recoverable": recoverable }),
            ),
            AgentEvent::Compacting {
                current_tokens,
                threshold,
            } => (
                EVENT_COMPACTING,
                serde_json::json!({ "currentTokens": current_tokens, "threshold": threshold }),
            ),
            AgentEvent::Compacted(new_tokens) => (
                EVENT_COMPACTED,
                serde_json::json!({ "newTokens": new_tokens }),
            ),
            AgentEvent::ApprovalNeeded {
                tool_name,
                args,
                diff,
            } => (
                EVENT_APPROVAL_NEEDED,
                serde_json::json!({ "tool": tool_name, "args": args, "diff": diff }),
            ),
            AgentEvent::StateChanged(state) => {
                (EVENT_STATE_CHANGED, serde_json::json!({ "state": state }))
            }
            AgentEvent::ContextUpdated(files) => {
                (EVENT_CONTEXT_UPDATED, serde_json::json!({ "files": files }))
            }
            AgentEvent::PlanUpdated => (EVENT_PLAN_UPDATED, serde_json::json!({})),
            AgentEvent::PlanReviewRequested { plan_content } => (
                EVENT_PLAN_REVIEW,
                serde_json::json!({ "content": plan_content }),
            ),
            AgentEvent::QuestionAsked {
                question,
                options,
                multi_select,
            } => (
                "agent:question",
                serde_json::json!({
                    "question": question,
                    "options": options,
                    "multiSelect": multi_select,
                }),
            ),
            AgentEvent::SubAgentStarted {
                id,
                description,
                agent_type,
            } => (
                EVENT_SUB_AGENT_STARTED,
                serde_json::json!({ "id": id, "description": description, "agentType": agent_type }),
            ),
            AgentEvent::SubAgentCompleted {
                id,
                output,
                tool_calls,
                elapsed_ms,
            } => (
                EVENT_SUB_AGENT_COMPLETED,
                serde_json::json!({ "id": id, "output": output, "toolCalls": tool_calls, "elapsedMs": elapsed_ms }),
            ),
        };
        self.emit(event_name, payload);
    }

    fn emit_sub_agent(&self, sub_agent_id: &str, event: oa_core::agent::engine::AgentEvent<'_>) {
        use oa_core::agent::engine::AgentEvent;
        let payload = match event {
            AgentEvent::ToolCall {
                id,
                name,
                arguments,
            } => serde_json::json!({
                "subAgentId": sub_agent_id,
                "kind": "tool_call",
                "id": id, "name": name, "arguments": arguments,
            }),
            AgentEvent::ToolResult {
                id,
                name,
                is_error,
                duration_ms,
                ..
            } => serde_json::json!({
                "subAgentId": sub_agent_id,
                "kind": "tool_result",
                "id": id, "name": name,
                "isError": is_error, "durationMs": duration_ms,
            }),
            _ => return, // Thinking / Reasoning / Token 不转发
        };
        self.emit(EVENT_SUB_AGENT_EVENT, payload);
    }
}
