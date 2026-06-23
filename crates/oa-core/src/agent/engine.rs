//! Agent 引擎核心 — 思考-行动-观察循环的编排器。
//!
//! 负责：构建 LLM 请求 → 解析响应 → 执行工具 → 反馈结果 → 循环
//! 直到 LLM 返回纯文本回复、达到最大轮次或发生错误。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

use serde_json::Value;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use std::path::PathBuf;

use super::state::AgentState;
use super::sub_agent::{SubAgentResult, SubAgentType};
use crate::config::settings::{AgentConfig, CompactionStrategy, ContextConfig, PermissionMode};
use crate::conversation::message::FileChangeRecord;
use crate::conversation::store::ConversationStore;
use crate::error::AgentError;
use crate::hooks::{HookContext, HookDispatcher, HookEvent, HookOutcome};
use crate::llm::client::LlmClient;
use crate::llm::deepseek::DeepSeekModelCapabilities;
use crate::llm::token_counter::TokenCounter;
use crate::llm::types::{ChatMessage, TokenUsage, ToolDef};
use crate::mcp::{McpManager, McpPermission};
use crate::tools::bash::BashTool;
use crate::tools::{ToolContext, ToolRegistry};

/// Agent 事件枚举 — 消除 trait 方法膨胀，新增事件类型只需加 variant
#[derive(Debug, Clone)]
pub enum AgentEvent<'a> {
    Thinking {
        request_id: &'a str,
        message_count: usize,
        tool_count: usize,
    },
    Reasoning(&'a str),
    Token(&'a str),
    ToolCall {
        id: &'a str,
        name: &'a str,
        arguments: &'a Value,
    },
    ToolResult {
        id: &'a str,
        name: &'a str,
        content: &'a str,
        is_error: bool,
        duration_ms: u64,
    },
    Message {
        content: &'a str,
        usage: Option<&'a TokenUsage>,
        file_changes: &'a [FileChangeRecord],
    },
    Done(&'a RunSummary),
    Error {
        message: &'a str,
        code: &'a str,
        recoverable: bool,
    },
    Compacting {
        current_tokens: usize,
        threshold: usize,
    },
    Compacted(usize),
    ApprovalNeeded {
        tool_name: &'a str,
        args: &'a Value,
        diff: Option<&'a Value>,
    },
    StateChanged(&'a str),
    ContextUpdated(&'a [ContextFileEntry]),
    /// 计划文件已更新（Plan 模式前端实时展示）
    PlanUpdated,
    /// 计划待审查 — 模型写完计划，等待用户反馈
    PlanReviewRequested {
        plan_content: &'a str,
    },
    /// 模型向用户提问
    QuestionAsked {
        question: &'a str,
        options: &'a Value,
        multi_select: bool,
    },
    /// 子 Agent 已启动
    SubAgentStarted {
        id: &'a str,
        description: &'a str,
        agent_type: &'a str,
    },
    /// 子 Agent 已完成
    SubAgentCompleted {
        id: &'a str,
        output: &'a str,
        tool_calls: u32,
        elapsed_ms: u64,
    },
}

/// 事件发射器 trait — 由上层（Tauri 或测试）实现
pub trait EventEmitter: Send + Sync {
    fn emit(&self, event: AgentEvent<'_>);
    fn emit_sub_agent(&self, _sub_agent_id: &str, _event: AgentEvent<'_>) {}
}

impl<T: ?Sized + EventEmitter> EventEmitter for std::sync::Arc<T> {
    fn emit(&self, event: AgentEvent<'_>) {
        (**self).emit(event)
    }

    fn emit_sub_agent(&self, sub_agent_id: &str, event: AgentEvent<'_>) {
        (**self).emit_sub_agent(sub_agent_id, event)
    }
}

/// 上下文文件条目（用于 context:updated 事件）
#[derive(Debug, Clone, serde::Serialize)]
pub struct ContextFileEntry {
    pub path: String,
    pub token_estimate: usize,
    pub status: FileStatus,
}

/// 文件状态
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Read,
    Modified,
    Created,
}

/// Agent 运行配置
// AgentConfig 和 CompactionStrategy 现在从 crate::config::settings 导入

/// Agent 运行结果
#[derive(Debug)]
pub struct RunSummary {
    /// 本轮对话 ID
    pub conversation_id: Uuid,
    /// 最终回复文本
    pub final_message: String,
    /// 本轮 LLM API 返回的 token 用量
    pub round_usage: TokenUsage,
    /// 整个对话历史的 token 估算（由 TokenCounter 计算）
    pub context_tokens: usize,
    /// Token 用量分解
    pub token_breakdown: TokenBreakdown,
    /// 上下文窗口大小（来自配置）
    pub context_window_size: usize,
    /// 执行耗时（毫秒）
    pub elapsed_ms: u64,
    /// 执行的工具调用次数
    pub tool_calls_count: u32,
    /// 本轮运行指标
    pub metrics: RunMetrics,
    /// 本轮实际应用的文件改动
    pub file_changes: Vec<FileChangeRecord>,
}

/// Agent 单轮运行指标。
#[derive(Debug, Clone, Default)]
pub struct RunMetrics {
    pub tool_success_count: u32,
    pub tool_error_count: u32,
    pub compaction_count: u32,
    pub error_type: Option<String>,
}

#[derive(Debug, Clone)]
struct PendingFileChange {
    path: String,
    original: String,
    modified: String,
    tool_name: String,
}

impl PendingFileChange {
    fn into_record(self, tool_call_id: String) -> FileChangeRecord {
        FileChangeRecord::new(
            self.path,
            self.original,
            self.modified,
            tool_call_id,
            self.tool_name,
        )
    }

    fn from_dry_run(tool_name: impl Into<String>, content: &str) -> Option<Self> {
        let proposal: Value = serde_json::from_str(content).ok()?;
        Some(Self {
            path: proposal.get("file_path")?.as_str()?.to_string(),
            original: proposal.get("original")?.as_str()?.to_string(),
            modified: proposal.get("new")?.as_str()?.to_string(),
            tool_name: tool_name.into(),
        })
    }

    fn to_diff(&self) -> Value {
        serde_json::json!({
            "original": self.original,
            "new": self.modified,
        })
    }
}

/// 上下文 token 用量分解
#[derive(Debug, Clone, Default)]
pub struct TokenBreakdown {
    /// 系统提示词占用的 token 数
    pub system_prompt: usize,
    /// 工具定义占用的 token 数
    pub tools: usize,
    /// 对话消息（user/assistant/tool）占用的 token 数
    pub messages: usize,
}

/// Agent 引擎 — 管理单次用户请求的完整生命周期
pub struct AgentEngine {
    conversation_id: Uuid,
    pub(crate) llm_client: Arc<LlmClient>,
    pub(crate) tool_registry: Arc<ToolRegistry>,
    pub(crate) agent_config: AgentConfig,
    pub(crate) context_config: ContextConfig,
    pub(crate) state: AgentState,
    pub(crate) history: Vec<ChatMessage>,
    pub(crate) cancellation_token: CancellationToken,
    pub(crate) token_counter: TokenCounter,
    pub(crate) workspace_root: PathBuf,
    pub(crate) pending_approval:
        Arc<parking_lot::Mutex<Option<oneshot::Sender<super::approval::ApprovalAction>>>>,
    pub(crate) pending_question: Arc<parking_lot::Mutex<Option<oneshot::Sender<Value>>>>,
    pub(crate) pending_plan_review: Arc<parking_lot::Mutex<Option<oneshot::Sender<Value>>>>,
    pub(crate) context_files: Arc<std::sync::RwLock<Vec<ContextFileEntry>>>,
    /// MCP 连接管理器（None = 未配置或未连接任何 server）
    pub(crate) mcp_manager: Option<Arc<McpManager>>,
    /// Hook 分发器
    pub(crate) hook_dispatcher: Arc<HookDispatcher>,
    /// 对话存储（后台子 Agent 完成时写入结果）
    pub(crate) conversation_store: Option<Arc<parking_lot::RwLock<ConversationStore>>>,
    /// 多层次上下文压缩管道
    pub(crate) compaction_pipeline: crate::agent::compaction::CompactionPipeline,
    /// 是否为子 Agent（控制 enter_plan_mode 等工具的可用性）
    pub(crate) is_sub_agent: bool,
}

impl AgentEngine {
    /// 创建新的 Agent 引擎
    pub fn new(
        llm_client: Arc<LlmClient>,
        tool_registry: Arc<ToolRegistry>,
        agent_config: AgentConfig,
        context_config: ContextConfig,
        cancellation_token: CancellationToken,
        workspace_root: PathBuf,
        pending_approval: Arc<
            parking_lot::Mutex<Option<oneshot::Sender<super::approval::ApprovalAction>>>,
        >,
        pending_question: Arc<parking_lot::Mutex<Option<oneshot::Sender<Value>>>>,
        pending_plan_review: Arc<parking_lot::Mutex<Option<oneshot::Sender<Value>>>>,
        context_files: Arc<std::sync::RwLock<Vec<ContextFileEntry>>>,
        mcp_manager: Option<Arc<McpManager>>,
        hook_dispatcher: Arc<HookDispatcher>,
        conversation_store: Option<Arc<parking_lot::RwLock<ConversationStore>>>,
    ) -> Self {
        let mut pipeline = crate::agent::compaction::CompactionPipeline::new(3);
        pipeline.add_layer(Box::new(crate::agent::compaction::SnipLayer::new(100_000)));
        Self {
            conversation_id: Uuid::new_v4(),
            llm_client,
            tool_registry,
            agent_config,
            context_config,
            state: AgentState::Idle,
            history: Vec::new(),
            cancellation_token,
            token_counter: TokenCounter::default(),
            workspace_root,
            pending_approval,
            pending_question,
            pending_plan_review,
            context_files,
            mcp_manager,
            hook_dispatcher,
            conversation_store,
            compaction_pipeline: pipeline,
            is_sub_agent: false,
        }
    }

    /// 使用已有对话 ID 创建引擎（恢复对话）
    pub fn with_conversation(
        llm_client: Arc<LlmClient>,
        tool_registry: Arc<ToolRegistry>,
        agent_config: AgentConfig,
        context_config: ContextConfig,
        conversation_id: Uuid,
        history: Vec<ChatMessage>,
        cancellation_token: CancellationToken,
        workspace_root: PathBuf,
        pending_approval: Arc<
            parking_lot::Mutex<Option<oneshot::Sender<super::approval::ApprovalAction>>>,
        >,
        pending_question: Arc<parking_lot::Mutex<Option<oneshot::Sender<Value>>>>,
        pending_plan_review: Arc<parking_lot::Mutex<Option<oneshot::Sender<Value>>>>,
        context_files: Arc<std::sync::RwLock<Vec<ContextFileEntry>>>,
        mcp_manager: Option<Arc<McpManager>>,
        hook_dispatcher: Arc<HookDispatcher>,
        conversation_store: Option<Arc<parking_lot::RwLock<ConversationStore>>>,
    ) -> Self {
        let mut pipeline = crate::agent::compaction::CompactionPipeline::new(3);
        pipeline.add_layer(Box::new(crate::agent::compaction::SnipLayer::new(100_000)));
        Self {
            conversation_id,
            llm_client,
            tool_registry,
            agent_config,
            context_config,
            state: AgentState::Idle,
            history,
            cancellation_token,
            token_counter: TokenCounter::default(),
            workspace_root,
            pending_approval,
            pending_question,
            pending_plan_review,
            context_files,
            mcp_manager,
            hook_dispatcher,
            conversation_store,
            compaction_pipeline: pipeline,
            is_sub_agent: false,
        }
    }

    /// 等待用户审查计划，返回 action 和 comment
    async fn request_plan_review(&mut self) -> Result<(String, String), ()> {
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.pending_plan_review.lock();
            *guard = Some(tx);
        }
        let feedback: Value = match rx.await {
            Ok(f) => f,
            Err(_) => return Err(()),
        };
        let action = feedback
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let comment = feedback
            .get("comment")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        Ok((action, comment))
    }

    /// 解析工具调用参数，失败时返回空对象并记录日志
    fn parse_tool_args(call: &crate::llm::types::ToolCall) -> Value {
        serde_json::from_str(&call.function.arguments).unwrap_or_else(|e| {
            warn!("工具 {} 参数 JSON 解析失败：{e}", call.function.name);
            Value::default()
        })
    }

    /// 判断工具是否需要用户审批
    fn needs_approval(&self, tool_name: &str) -> bool {
        // 需要用户交互的工具始终审批（如 enter_plan_mode、exit_plan_mode）
        let requires_interaction = self
            .tool_registry
            .get_metadata(tool_name)
            .map(|m| m.requires_user_interaction)
            .unwrap_or(false);
        if requires_interaction {
            return true;
        }
        if self.agent_config.permission_mode == PermissionMode::Auto {
            return false;
        }
        // plan_write / manage_todo_list 总是自动通过（只操作计划/任务元文件）
        if matches!(tool_name, "plan_write" | "manage_todo_list") {
            return false;
        }
        // Edit 模式：只读工具自动通过，写入/执行需审批
        self.tool_registry
            .get_metadata(tool_name)
            .map(|m| !m.is_read_only)
            .unwrap_or(true)
    }

    /// 请求用户审批工具调用，返回 true 表示批准。
    /// 通道传递 ApprovalAction 枚举（Deny / Approve / ApproveAndSwitchToAuto）
    async fn request_approval(
        &mut self,
        tool_name: &str,
        args: &Value,
        diff: Option<Value>,
        emitter: std::sync::Arc<dyn EventEmitter + Send + Sync>,
    ) -> bool {
        info!("[Agent] 等待用户审批工具：{tool_name}");
        let (tx, rx) = oneshot::channel();
        {
            let mut guard = self.pending_approval.lock();
            *guard = Some(tx);
        }

        let enriched_args;
        let event_args = if tool_name == "bash" {
            enriched_args = enrich_bash_approval_args(args);
            &enriched_args
        } else {
            args
        };

        emitter.emit(AgentEvent::ApprovalNeeded {
            tool_name,
            args: event_args,
            diff: diff.as_ref(),
        });

        match rx.await {
            Ok(super::approval::ApprovalAction::Deny) => false,
            Ok(super::approval::ApprovalAction::Approve) => true,
            Ok(super::approval::ApprovalAction::ApproveAndSwitchToAuto) => {
                self.agent_config.permission_mode = PermissionMode::Auto;
                info!("[Agent] 审批通过并切换到 Auto 模式");
                true
            }
            Err(_) => false,
        }
    }

    /// 运行子 Agent — 由 agent 工具触发
    fn run_sub_agent_detached(
        mut sub_engine: AgentEngine,
        prompt: String,
        parent_tool_id: String,
        parent_emitter: std::sync::Arc<dyn EventEmitter + Send + Sync>,
        tool_defs: Vec<ToolDef>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = SubAgentResult> + Send>> {
        Box::pin(async move {
            let start = Instant::now();

            let sub_emitter: std::sync::Arc<dyn EventEmitter + Send + Sync> =
                std::sync::Arc::new(SubAgentEmitter {
                    parent: parent_emitter.clone(),
                    sub_agent_id: parent_tool_id.to_string(),
                });

            let run_result_future: std::pin::Pin<
                Box<dyn std::future::Future<Output = Result<RunSummary, AgentError>> + Send>,
            > = Box::pin(sub_engine.run_with_tools(prompt, sub_emitter, Some(&tool_defs)));
            let run_result = run_result_future.await;

            let elapsed_ms = start.elapsed().as_millis() as u64;

            match run_result {
                Ok(summary) => SubAgentResult {
                    output: summary.final_message,
                    is_error: false,
                    tool_calls: summary.tool_calls_count,
                    elapsed_ms,
                },
                Err(e) => SubAgentResult {
                    output: format!("子 Agent 执行失败：{e}"),
                    is_error: true,
                    tool_calls: 0,
                    elapsed_ms,
                },
            }
        })
    }

    /// 获取当前对话 ID
    pub fn conversation_id(&self) -> Uuid {
        self.conversation_id
    }

    /// 获取当前状态
    pub fn state(&self) -> &AgentState {
        &self.state
    }

    /// 获取对话历史
    pub fn history(&self) -> &[ChatMessage] {
        &self.history
    }

    /// 计算上下文 token 分解，返回 (total, breakdown)
    fn compute_context_stats(&self) -> (usize, TokenBreakdown) {
        let mut system_tokens = 0usize;
        let mut msg_tokens = 0usize;

        for m in &self.history {
            let t = self.token_counter.count_message(m);
            if m.role == crate::llm::types::Role::System {
                system_tokens += t;
            } else {
                msg_tokens += t;
            }
        }

        let tool_defs = self.tool_registry.all_definitions();
        let mut tool_tokens = 0usize;
        for td in &tool_defs {
            if let Ok(json) = serde_json::to_string(td) {
                tool_tokens += self.token_counter.count(&json);
            }
        }

        let total = system_tokens + tool_tokens + msg_tokens;
        (
            total,
            TokenBreakdown {
                system_prompt: system_tokens,
                tools: tool_tokens,
                messages: msg_tokens,
            },
        )
    }

    /// 跟踪工具访问的文件，更新上下文文件列表
    fn track_context_file(
        &mut self,
        tool_name: &str,
        args: &Value,
        result_content: &str,
        is_error: bool,
    ) {
        if is_error {
            return;
        }

        let tool = match self.tool_registry.get(tool_name) {
            Some(t) => t,
            None => return,
        };
        let file_path = match tool.file_path_from_args(args) {
            Some(p) => p.to_string(),
            None => return,
        };

        let status = if tool.is_file_writer() {
            FileStatus::Modified
        } else {
            FileStatus::Read
        };

        let token_estimate = self.token_counter.count(result_content);

        if let Ok(mut files) = self.context_files.write() {
            // 更新已有条目或追加新条目
            if let Some(existing) = files.iter_mut().find(|f| f.path == file_path) {
                // 状态升级：Read → Modified/Created
                if status != FileStatus::Read {
                    existing.status = status.clone();
                }
                existing.token_estimate = token_estimate;
            } else {
                files.push(ContextFileEntry {
                    path: file_path,
                    token_estimate,
                    status,
                });
            }
        }
    }

    /// 运行一条用户消息的完整处理流程
    ///
    /// 这是 Agentic Loop 的入口：接收用户消息，
    /// 反复执行思考-行动-观察循环，直到产生最终回复。
    pub async fn run(
        &mut self,
        user_message: String,
        emitter: std::sync::Arc<dyn EventEmitter + Send + Sync>,
    ) -> Result<RunSummary, AgentError> {
        self.run_with_tools(user_message, emitter.clone(), None)
            .await
    }

    /// 将 ToolDefinition 列表转为 OpenAI 格式的 ToolDef
    fn to_openai_tools(defs: &[crate::tools::ToolDefinition]) -> Vec<ToolDef> {
        defs.iter()
            .map(|td| ToolDef {
                type_: "function".into(),
                function: crate::llm::types::ToolFunctionDef {
                    name: td.function.name.clone(),
                    description: td.function.description.clone(),
                    parameters: td.function.parameters.clone(),
                },
            })
            .collect()
    }

    /// 运行并允许外部传入工具定义（用于子 Agent 工具限制）
    async fn run_with_tools(
        &mut self,
        user_message: String,
        emitter: std::sync::Arc<dyn EventEmitter + Send + Sync>,
        override_tools: Option<&[ToolDef]>,
    ) -> Result<RunSummary, AgentError> {
        let start = Instant::now();
        let mut total_usage = TokenUsage::default();
        let mut tool_calls_count = 0u32;
        let mut compaction_count = 0u32;
        let run_history_start = self.history.len();
        let mut pending_file_changes: HashMap<String, PendingFileChange> = HashMap::new();
        let mut applied_file_changes: Vec<FileChangeRecord> = Vec::new();

        // 添加系统提示词（仅当历史中不存在 system 消息时）
        let has_system = self
            .history
            .iter()
            .any(|m| m.role == crate::llm::types::Role::System);
        if !has_system && !self.agent_config.system_prompt.is_empty() {
            self.history
                .insert(0, ChatMessage::system(&self.agent_config.system_prompt));
        }

        // 追加用户消息
        self.history.push(ChatMessage::user(&user_message));

        // 获取可用工具定义
        let mut tool_defs_openai: Vec<ToolDef> = if let Some(tools) = override_tools {
            tools.to_vec()
        } else {
            Self::to_openai_tools(&self.tool_registry.all_definitions())
        };

        // 注入 MCP 工具定义
        if let Some(ref mcp) = self.mcp_manager {
            for (full_name, tool_def) in mcp.all_tool_defs() {
                tool_defs_openai.push(ToolDef {
                    type_: "function".into(),
                    function: crate::llm::types::ToolFunctionDef {
                        name: full_name.clone(),
                        description: tool_def
                            .description
                            .clone()
                            .unwrap_or_else(|| full_name.clone()),
                        parameters: tool_def.input_schema.clone(),
                    },
                });
            }
        }

        let tools = if tool_defs_openai.is_empty() {
            None
        } else {
            Some(tool_defs_openai)
        };

        // ── 思考-行动-观察循环 ──
        let mut full_text = String::new();
        let mut reasoning_content = String::new();
        let mut tool_call_deltas: Vec<crate::llm::types::StreamToolCallDelta> = Vec::new();

        loop {
            // 检查取消
            if self.cancellation_token.is_cancelled() {
                self.state = AgentState::Error {
                    message: "操作已被取消".into(),
                    recoverable: false,
                };
                emitter.emit(AgentEvent::StateChanged("error"));
                return Err(AgentError::Cancelled);
            }

            // 检查最大轮次
            let current_round = self.state.tool_round();
            if current_round >= self.agent_config.max_tool_rounds {
                warn!("达到最大工具轮次限制 {}", self.agent_config.max_tool_rounds);
                emitter.emit(AgentEvent::Error {
                    message: &format!(
                        "达到最大工具调用轮次（{}）",
                        self.agent_config.max_tool_rounds
                    ),
                    code: "max_rounds_exceeded",
                    recoverable: false,
                });
                break;
            }

            // 压缩历史（如果需要，可能调用 LLM 生成摘要）
            compaction_count += self.compact_if_needed(emitter.clone()).await?;

            // ── 思考阶段 ──
            let request_id = Uuid::new_v4();
            self.state = AgentState::Thinking {
                request_id,
                start_time: Instant::now(),
                message_count: self.history.len(),
                tool_round: current_round + 1,
            };
            emitter.emit(AgentEvent::StateChanged("thinking"));

            debug!(
                "发送 LLM 请求，{} 条消息，{} 个工具",
                self.history.len(),
                tools.as_ref().map(|t: &Vec<ToolDef>| t.len()).unwrap_or(0)
            );
            let request_id_str = request_id.to_string();
            let tool_count = tools.as_ref().map(|t: &Vec<ToolDef>| t.len()).unwrap_or(0);
            emitter.emit(AgentEvent::Thinking {
                request_id: &request_id_str,
                message_count: self.history.len(),
                tool_count,
            });

            // 发送流式 LLM 请求（带模型回退）
            let fallback = self.agent_config.fallback_model.clone();
            let stream_result: Result<
                std::pin::Pin<
                    Box<
                        dyn futures_util::Stream<
                                Item = Result<
                                    crate::llm::types::StreamChunk,
                                    crate::error::LlmError,
                                >,
                            > + Send,
                    >,
                >,
                crate::error::AgentError,
            > = match self
                .llm_client
                .chat_stream(
                    &self.history,
                    tools.as_deref(),
                    Some(self.agent_config.max_tokens),
                    Some(self.agent_config.temperature),
                    self.agent_config.reasoning_effort.as_ref(),
                )
                .await
            {
                Ok(s) => Ok(Box::pin(s)),
                Err(e) => {
                    if let Some(ref fb) = fallback {
                        info!("主模型请求失败（{e}），尝试回退模型：{fb}");
                        match self
                            .llm_client
                            .chat_stream_with_model(
                                &self.history,
                                tools.as_deref(),
                                Some(self.agent_config.max_tokens),
                                Some(self.agent_config.temperature),
                                self.agent_config.reasoning_effort.as_ref(),
                                Some(fb),
                            )
                            .await
                        {
                            Ok(s) => Ok(Box::pin(s)),
                            Err(fb_err) => {
                                info!("回退模型也失败：{fb_err}");
                                self.state = AgentState::Error {
                                    message: format!(
                                        "主模型失败（{e}），回退模型也失败（{fb_err}）"
                                    ),
                                    recoverable: e.is_retryable() || fb_err.is_retryable(),
                                };
                                emitter.emit(AgentEvent::StateChanged("error"));
                                Err(AgentError::Llm(fb_err))
                            }
                        }
                    } else {
                        self.state = AgentState::Error {
                            message: e.to_string(),
                            recoverable: e.is_retryable(),
                        };
                        emitter.emit(AgentEvent::StateChanged("error"));
                        Err(AgentError::Llm(e))
                    }
                }
            };
            let stream = stream_result?;

            // 收集流式响应的文本和工具调用（每轮重置）
            full_text.clear();
            reasoning_content.clear();
            tool_call_deltas.clear();
            let mut final_usage: Option<TokenUsage> = None;
            let mut token_count = 0u32;
            let mut was_truncated = false;

            // 创建流式工具执行器 — 跟踪 delta 完成状态，
            // 为后续的流式并行执行提供基础
            let mut streaming_executor =
                crate::agent::streaming_executor::StreamingToolExecutor::new(
                    self.workspace_root.clone(),
                    self.agent_config.tool_timeout_ms,
                );

            use futures_util::StreamExt;
            let mut stream = stream; // make it mut for .next()
            while let Some(chunk_result) = stream.as_mut().next().await {
                if self.cancellation_token.is_cancelled() {
                    return Err(AgentError::Cancelled);
                }
                match chunk_result {
                    Ok(chunk) => {
                        // 收集 usage（通常在最后一个 chunk 中）
                        if let Some(ref usage) = chunk.usage {
                            if final_usage.is_none() {
                                final_usage = Some(usage.clone());
                            }
                        }
                        for choice in &chunk.choices {
                            // 处理思考内容增量（DeepSeek thinking mode）
                            if let Some(ref rc) = choice.delta.reasoning_content {
                                if !rc.is_empty() {
                                    reasoning_content.push_str(rc);
                                    emitter.emit(AgentEvent::Reasoning(rc));
                                }
                            }
                            // 处理文本增量
                            if let Some(ref content) = choice.delta.content {
                                if !content.is_empty() {
                                    full_text.push_str(content);
                                    emitter.emit(AgentEvent::Token(content));
                                    token_count += 1;
                                }
                            }
                            // 处理工具调用增量
                            if let Some(ref tc_deltas) = choice.delta.tool_calls {
                                for delta in tc_deltas {
                                    // 同时喂给流式执行器（用于跟踪完成状态）
                                    streaming_executor.feed_delta(delta);

                                    let idx = delta.index.unwrap_or(0) as usize;
                                    if idx >= tool_call_deltas.len() {
                                        tool_call_deltas.resize(
                                            idx + 1,
                                            crate::llm::types::StreamToolCallDelta {
                                                index: Some(idx as u32),
                                                id: None,
                                                type_: None,
                                                function: None,
                                            },
                                        );
                                    }
                                    let target = &mut tool_call_deltas[idx];
                                    if let Some(ref id) = delta.id {
                                        target.id = Some(id.clone());
                                    }
                                    if let Some(ref type_) = delta.type_ {
                                        target.type_ = Some(type_.clone());
                                    }
                                    if let Some(ref func_delta) = delta.function {
                                        let f = target.function.get_or_insert_with(|| {
                                            crate::llm::types::StreamFunctionDelta {
                                                name: None,
                                                arguments: None,
                                            }
                                        });
                                        if let Some(ref name) = func_delta.name {
                                            f.name = Some(name.clone());
                                        }
                                        if let Some(ref args) = func_delta.arguments {
                                            f.arguments = Some(
                                                f.arguments
                                                    .as_ref()
                                                    .map(|a| format!("{a}{args}"))
                                                    .unwrap_or_else(|| args.clone()),
                                            );
                                        }
                                    }
                                }
                            }

                            // 检测 max_tokens 截断
                            if choice.finish_reason.as_deref() == Some("length") {
                                was_truncated = true;
                            }
                        }
                    }
                    Err(e) => {
                        warn!("流式接收错误：{e}");
                        if full_text.is_empty() {
                            // 尚未收到有效内容，向上返回错误
                            return Err(AgentError::Llm(crate::error::LlmError::Stream(format!(
                                "流中断：{e}"
                            ))));
                        }
                        // 已有部分内容，继续处理但标记截断
                        full_text.push_str("\n\n[流式传输中断，回复可能不完整]");
                        break;
                    }
                }
            }

            // 标记所有工具调用为完成（流已结束）
            for (idx, _) in tool_call_deltas.iter().enumerate() {
                streaming_executor.mark_complete(idx);
            }
            debug!(
                "流式执行器：{} 个工具调用已标记完成",
                streaming_executor.completed_count() + streaming_executor.pending_count()
            );

            // 累计 token 用量
            if let Some(ref usage) = final_usage {
                total_usage.prompt_tokens += usage.prompt_tokens;
                total_usage.completion_tokens += usage.completion_tokens;
                total_usage.total_tokens += usage.total_tokens;
            } else {
                // 估算用量
                total_usage.completion_tokens += token_count;
                total_usage.total_tokens += token_count;
            }

            let has_tool_calls = !tool_call_deltas.is_empty();

            // max_tokens 截断恢复：借鉴 cc-haha 的 max_output_tokens_recovery
            // 当输出因 token 限制被截断且无工具调用时，注入恢复消息重试
            // 最多重试 3 次，之后使用 ESCALATED_MAX_TOKENS（64K）升级重试
            const MAX_RECOVERY: u32 = 3;
            const ESCALATED_MAX_TOKENS: u32 = 64_000;
            static RECOVERY_COUNT: std::sync::atomic::AtomicU32 =
                std::sync::atomic::AtomicU32::new(0);

            if was_truncated && !full_text.is_empty() && !has_tool_calls {
                let recovery = RECOVERY_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if recovery < MAX_RECOVERY {
                    // 保存已输出的内容，注入恢复消息
                    self.history.push(if reasoning_content.is_empty() {
                        ChatMessage::assistant(&full_text)
                    } else {
                        ChatMessage::assistant_with_reasoning(&full_text, &reasoning_content)
                    });
                    self.history.push(ChatMessage::user(
                        "输出 token 限制已命中。直接继续——不要道歉，\
                         不要回顾你正在做什么，不要重新开始。从截断的地方继续。",
                    ));
                    info!(
                        "max_output_tokens 恢复（{}/{}）：注入继续提示",
                        recovery + 1,
                        MAX_RECOVERY
                    );
                    continue;
                } else if recovery == MAX_RECOVERY {
                    // 升级重试：使用更大的 max_tokens
                    info!(
                        "max_output_tokens 恢复：升级到 {} tokens 重试",
                        ESCALATED_MAX_TOKENS
                    );
                    self.history.push(if reasoning_content.is_empty() {
                        ChatMessage::assistant(&full_text)
                    } else {
                        ChatMessage::assistant_with_reasoning(&full_text, &reasoning_content)
                    });
                    self.history.push(ChatMessage::user(
                        "输出 token 限制再次命中，已提升限制。直接继续。",
                    ));
                    continue;
                }
                // 超出最大恢复次数，标记并继续
                warn!("max_output_tokens 恢复已达到最大次数");
                full_text.push_str("\n\n*[回复因 token 限制被截断，可能不完整]*");
                RECOVERY_COUNT.store(0, std::sync::atomic::Ordering::Relaxed);
            } else if was_truncated && has_tool_calls {
                // 生成工具调用时被截断 — 无法可靠恢复
                warn!("LLM 回复在生成工具调用时被截断（{} 字符）", full_text.len());
                full_text.push_str("\n\n*[回复因 token 限制被截断，可能不完整]*");
            }

            // 累计 token 用量
            if let Some(ref usage) = final_usage {
                total_usage.prompt_tokens += usage.prompt_tokens;
                total_usage.completion_tokens += usage.completion_tokens;
                total_usage.total_tokens += usage.total_tokens;
            } else {
                // 估算用量
                total_usage.completion_tokens += token_count;
                total_usage.total_tokens += token_count;
            }

            let has_tool_calls = !tool_call_deltas.is_empty();

            if has_tool_calls {
                // ── 行动阶段（有工具调用）──
                // 从流式增量中重建完整 ToolCall
                let tool_calls: Vec<crate::llm::types::ToolCall> = tool_call_deltas
                    .iter()
                    .filter_map(|d| {
                        let func = d.function.as_ref()?;
                        Some(crate::llm::types::ToolCall {
                            id: d.id.clone().unwrap_or_default(),
                            type_: d.type_.clone().unwrap_or_else(|| "function".into()),
                            function: crate::llm::types::ToolFunctionCall {
                                name: func.name.clone().unwrap_or_default(),
                                arguments: func.arguments.clone().unwrap_or_default(),
                            },
                        })
                    })
                    .collect();

                let assistant_content = if full_text.is_empty() {
                    None
                } else {
                    Some(full_text.clone())
                };

                // 记录 Assistant 消息（含工具调用 + reasoning_content）
                self.history.push({
                    let mut msg =
                        ChatMessage::assistant_with_tools(assistant_content, tool_calls.clone());
                    if !reasoning_content.is_empty() {
                        msg.reasoning_content = Some(reasoning_content.clone());
                    }
                    msg
                });

                info!("[Agent] 开始执行 {} 个工具调用", tool_calls.len());

                // ── 流式提前执行：并发安全的工具无需等待审批，直接启动 ──
                // 借鉴 cc-haha StreamingToolExecutor 的提前执行优化：
                // 只读/并发安全工具在流结束后就立即执行，与非安全工具的
                // 审批流程并行进行，减少端到端延迟。
                let mut stream_executed: std::collections::HashMap<
                    String,
                    crate::tools::ToolOutput,
                > = std::collections::HashMap::new();
                {
                    let safe_calls: Vec<_> = tool_calls
                        .iter()
                        .filter(|tc| {
                            // 跳过特殊工具（agent, skill 等由引擎拦截）
                            if matches!(
                                tc.function.name.as_str(),
                                "agent" | "skill" | "ask_user_question" | "plan_write"
                            ) || tc.function.name.starts_with(crate::mcp::MCP_PREFIX)
                            {
                                return false;
                            }
                            if self
                                .tool_registry
                                .get_metadata(&tc.function.name)
                                .map(|t| t.is_file_writer)
                                .unwrap_or(false)
                            {
                                return false;
                            }
                            // 检查是否需要审批
                            !self.needs_approval(&tc.function.name)
                        })
                        .collect();

                    if !safe_calls.is_empty() {
                        info!("流式提前执行：启动 {} 个并发安全工具", safe_calls.len());
                        let mut safe_futures: Vec<
                            std::pin::Pin<
                                Box<
                                    dyn std::future::Future<
                                            Output = (String, crate::tools::ToolOutput),
                                        > + Send,
                                >,
                            >,
                        > = Vec::new();

                        let registry = self.tool_registry.clone();
                        let workspace = self.workspace_root.clone();
                        let timeout = self.agent_config.tool_timeout_ms;
                        let cancel = self.cancellation_token.clone();
                        let emitter = emitter.clone();

                        for tc in &safe_calls {
                            let args: Value =
                                serde_json::from_str(&tc.function.arguments).unwrap_or_default();
                            let tool_name = tc.function.name.clone();
                            let call_id = tc.id.clone();
                            let registry = registry.clone();
                            let workspace = workspace.clone();
                            let cancel = cancel.clone();
                            let emitter = emitter.clone();

                            safe_futures.push(Box::pin(async move {
                                if cancel.is_cancelled() {
                                    return (call_id, crate::tools::ToolOutput::error("已取消"));
                                }
                                let ctx = ToolContext {
                                    workspace_root: workspace,
                                    timeout_ms: timeout,
                                    dry_run: false,
                                };
                                emitter.emit(AgentEvent::ToolCall {
                                    id: &call_id,
                                    name: &tool_name,
                                    arguments: &args,
                                });
                                let start = Instant::now();
                                let result = registry.execute(&tool_name, ctx, args).await;
                                let dur = start.elapsed().as_millis() as u64;
                                emitter.emit(AgentEvent::ToolResult {
                                    id: &call_id,
                                    name: &tool_name,
                                    content: &result.content,
                                    is_error: result.is_error,
                                    duration_ms: dur,
                                });
                                (call_id, result)
                            }));
                        }

                        let pre_results = futures_util::future::join_all(safe_futures).await;
                        for (call_id, result) in pre_results {
                            stream_executed.insert(call_id, result);
                        }
                        info!("流式提前执行完成：{} 个工具已执行", stream_executed.len());
                    }
                }

                // 并发执行所有工具调用（不相互依赖的批量操作）
                self.state = AgentState::ExecutingTool {
                    tool_call_id: String::new(),
                    tool_name: String::new(),
                    tool_round: current_round + 1,
                    start_time: Instant::now(),
                };
                emitter.emit(AgentEvent::StateChanged("executing"));

                let cancel = self.cancellation_token.clone();
                let workspace = self.workspace_root.clone();
                let timeout = self.agent_config.tool_timeout_ms;
                let registry = self.tool_registry.clone();

                // 预检查和审批（对需要用户确认的工具）
                let mut approved_calls: Vec<crate::llm::types::ToolCall> = Vec::new();
                let mut pending_agents: Vec<(
                    crate::llm::types::ToolCall,
                    SubAgentType,
                    String,
                    bool,
                )> = Vec::new();
                let mut results_so_far = Vec::new();
                let is_edit_mode = self.agent_config.permission_mode == PermissionMode::Edit;

                for call in &tool_calls {
                    // 跳过已在流式阶段提前执行完成的工具
                    if let Some(pre_result) = stream_executed.get(&call.id) {
                        results_so_far.push((
                            call.clone(),
                            Ok(crate::tools::ToolOutput {
                                content: pre_result.content.clone(),
                                is_error: pre_result.is_error,
                            }),
                        ));
                        continue;
                    }

                    // ── AskUserQuestion：拦截提问工具，在引擎层处理 ──
                    if call.function.name == "ask_user_question" {
                        let args = Self::parse_tool_args(call);
                        let question = args.get("question").and_then(|v| v.as_str()).unwrap_or("");
                        let options = args.get("options").unwrap_or(&Value::Null);
                        let multi_select = args
                            .get("multiSelect")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);

                        let (tx, rx) = oneshot::channel();
                        {
                            let mut guard = self.pending_question.lock();
                            *guard = Some(tx);
                        }
                        emitter.emit(AgentEvent::QuestionAsked {
                            question,
                            options,
                            multi_select,
                        });

                        // 等待用户回答
                        let answer = match rx.await {
                            Ok(a) => a,
                            Err(_) => {
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    "用户取消了提问".into(),
                                    true,
                                ));
                                continue;
                            }
                        };

                        let answer_text =
                            serde_json::to_string(&answer).unwrap_or_else(|_| answer.to_string());
                        self.history
                            .push(ChatMessage::tool(call.id.clone(), answer_text, false));
                        tool_calls_count += 1;
                        continue;
                    }

                    // ── MCP 工具：路由到 MCP manager ──
                    if call.function.name.starts_with(crate::mcp::MCP_PREFIX) {
                        let mcp = self.mcp_manager.clone();
                        if let Some(mcp) = mcp {
                            let permission = mcp
                                .check_permission(&call.function.name)
                                .unwrap_or(McpPermission::Ask);

                            match permission {
                                McpPermission::Deny => {
                                    info!("MCP 工具被 deny 拒绝：{}", call.function.name);
                                    self.history.push(ChatMessage::tool(
                                        call.id.clone(),
                                        format!("MCP 工具 {} 已被管理员禁用", call.function.name),
                                        true,
                                    ));
                                    continue;
                                }
                                McpPermission::Ask => {
                                    let args = Self::parse_tool_args(call);
                                    if !self
                                        .request_approval(
                                            &call.function.name,
                                            &args,
                                            None,
                                            emitter.clone(),
                                        )
                                        .await
                                    {
                                        info!("用户拒绝了 MCP 工具：{}", call.function.name);
                                        self.history.push(ChatMessage::tool(
                                            call.id.clone(),
                                            "用户拒绝了此 MCP 工具调用".into(),
                                            true,
                                        ));
                                        tool_calls_count += 1;
                                        continue;
                                    }
                                }
                                McpPermission::Allow => {
                                    // 自动通过
                                }
                            }

                            let start = Instant::now();
                            let args = Self::parse_tool_args(call);
                            let tool_name = call.function.name.clone();
                            match mcp.execute(&tool_name, args).await {
                                Ok(result) => {
                                    let dur = start.elapsed().as_millis() as u64;
                                    info!("MCP 工具 {} 完成 ({}ms)", tool_name, dur);
                                    self.history.push(ChatMessage::tool(
                                        call.id.clone(),
                                        result,
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    warn!("MCP 工具 {} 执行失败：{e}", tool_name);
                                    self.history.push(ChatMessage::tool(
                                        call.id.clone(),
                                        e.to_string(),
                                        true,
                                    ));
                                }
                            }
                            tool_calls_count += 1;
                            continue;
                        } else {
                            // 无 MCP manager
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "MCP 服务未配置或未连接".into(),
                                true,
                            ));
                            continue;
                        }
                    }

                    // ── enter_plan_mode：进入 Plan 模式 ──
                    if call.function.name == "enter_plan_mode" {
                        // 子 Agent 中禁止
                        if self.is_sub_agent {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "EnterPlanMode 不能在子 Agent 中使用".into(),
                                true,
                            ));
                            continue;
                        }

                        if self.agent_config.permission_mode == PermissionMode::Plan {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "已在 Plan 模式中".into(),
                                false,
                            ));
                            continue;
                        }

                        // 请求用户确认（requires_user_interaction）
                        let args = Self::parse_tool_args(call);
                        if !self
                            .request_approval("enter_plan_mode", &args, None, emitter.clone())
                            .await
                        {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "用户取消了进入 Plan 模式".into(),
                                true,
                            ));
                            continue;
                        }

                        // 保存退出模式
                        self.agent_config.pre_plan_mode =
                            Some(self.agent_config.permission_mode.clone());
                        self.agent_config.permission_mode = PermissionMode::Plan;

                        // 注入 plan_mode system reminder（嵌入 tool_result，不单独 push user 消息）
                        let plan_path = self.workspace_root.join(crate::prompts::PLAN_FILENAME);
                        let reminder = if plan_path.exists() {
                            build_plan_mode_reentry_reminder(&self.workspace_root)
                        } else {
                            build_plan_mode_reminder(&self.workspace_root)
                        };
                        self.history.push(ChatMessage::tool(
                            call.id.clone(),
                            format!("已进入 Plan 模式。只能读文件、写计划文件和操作任务列表。完成后调用 exit_plan_mode 提交计划。\n\n{reminder}"),
                            false,
                        ));
                        emitter.emit(AgentEvent::StateChanged("plan"));
                        continue;
                    }

                    // ── exit_plan_mode：退出 Plan 模式，提交计划审查 ──
                    if call.function.name == "exit_plan_mode" {
                        if self.agent_config.permission_mode != PermissionMode::Plan {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "当前不在 Plan 模式".into(),
                                true,
                            ));
                            continue;
                        }

                        // 读取计划文件
                        let plan_path = self.workspace_root.join(crate::prompts::PLAN_FILENAME);
                        let plan_content = tokio::fs::read_to_string(&plan_path)
                            .await
                            .unwrap_or_else(|_| "(计划文件不存在或无法读取)".into());

                        emitter.emit(AgentEvent::PlanReviewRequested {
                            plan_content: &plan_content,
                        });

                        let (action, comment) = match self.request_plan_review().await {
                            Ok(r) => r,
                            Err(()) => {
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    "用户取消了计划审查".into(),
                                    true,
                                ));
                                continue;
                            }
                        };

                        match action.as_str() {
                            "approve" => {
                                // 恢复 pre_plan_mode
                                let restored = self
                                    .agent_config
                                    .pre_plan_mode
                                    .take()
                                    .unwrap_or(PermissionMode::Edit);
                                self.agent_config.permission_mode = restored;

                                // 注入退出提示（嵌入 tool_result，不单独 push user 消息）
                                let exit_reminder = format!(
                                    "\n\n<system-reminder>\n\
                                     ## 已退出 Plan 模式\n\n\
                                     现在可以编辑文件、执行工具和修改代码。\n\
                                     计划文件位于 {} 供参考。\n\
                                     </system-reminder>",
                                    plan_path.display()
                                );
                                let allowed_prompts_text =
                                    comment.strip_prefix("allowed_prompts:").unwrap_or("");
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    format!(
                                        "计划已批准，权限模式已恢复。\n\n## 计划内容\n\n{plan_content}\n\n## 声明的 Bash 权限\n{allowed_prompts_text}{exit_reminder}"
                                    ),
                                    false,
                                ));
                                emitter.emit(AgentEvent::StateChanged("edit"));
                            }
                            "modify" => {
                                let fb = if comment.is_empty() {
                                    "用户要求修改计划，但未给出具体意见。请询问具体需要调整的内容。"
                                        .to_string()
                                } else {
                                    format!(
                                        "用户审查了计划，提出以下修改意见：\n\n{comment}\n\n\
                                         请根据意见修订计划，然后重新调用 exit_plan_mode 提交。"
                                    )
                                };
                                self.history
                                    .push(ChatMessage::tool(call.id.clone(), fb, false));
                            }
                            "reject" => {
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    "用户拒绝了此计划。请重新设计方案，考虑不同的技术路线或架构。"
                                        .into(),
                                    true,
                                ));
                            }
                            _ => {
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    format!("收到未知审查结果：{action}"),
                                    false,
                                ));
                            }
                        }
                        tool_calls_count += 1;
                        continue;
                    }

                    // ── plan_write：Plan 模式下阻塞等审查，其他模式直接写入 ──
                    if call.function.name == "plan_write" {
                        let args = Self::parse_tool_args(call);
                        let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");

                        info!("[Agent] 执行工具：plan_write（{} 字符）", content.len());

                        // 写入计划文件
                        let plan_path = self.workspace_root.join(crate::prompts::PLAN_FILENAME);
                        if let Err(e) = tokio::fs::write(&plan_path, content).await {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                format!("写入计划文件失败：{e}"),
                                true,
                            ));
                            continue;
                        }

                        // Plan 模式和非 Plan 模式统一：只写文件，不触发审批
                        // 审批由 exit_plan_mode 统一处理
                        emitter.emit(AgentEvent::PlanUpdated);
                        self.history.push(ChatMessage::tool(
                            call.id.clone(),
                            "计划已更新。完成后调用 exit_plan_mode 提交审查。".into(),
                            false,
                        ));
                        tool_calls_count += 1;
                        continue;
                    }

                    // ── skill：激活技能，注入 body ──
                    if call.function.name == "skill" {
                        let args = Self::parse_tool_args(call);
                        let skill_name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");

                        if skill_name.is_empty() {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "skill 工具缺少必填参数：name".into(),
                                true,
                            ));
                            continue;
                        }

                        let body = self.agent_config.skills.get(skill_name);
                        match body {
                            Some(body) => {
                                info!("[Agent] Skill 已激活：{skill_name}");
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    format!(
                                        "技能「{skill_name}」已激活。按以下指令执行：\n\n{body}"
                                    ),
                                    false,
                                ));
                            }
                            None => {
                                warn!("[Agent] Skill 未找到：{skill_name}");
                                let available: Vec<&str> = self
                                    .agent_config
                                    .skills
                                    .keys()
                                    .map(|s| s.as_str())
                                    .collect();
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    format!(
                                        "未找到技能「{skill_name}」。可用技能：{}",
                                        available.join("、")
                                    ),
                                    true,
                                ));
                            }
                        }
                        tool_calls_count += 1;
                        continue;
                    }

                    // ── agent：收集到 pending_agents，稍后并行执行 ──
                    if call.function.name == "agent" {
                        let args = Self::parse_tool_args(call);
                        let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
                        let agent_type_str = args
                            .get("subagent_type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("general-purpose");
                        let run_in_background = args
                            .get("run_in_background")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let description = args
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");

                        let sub_type = match agent_type_str {
                            "explore" => SubAgentType::Explore,
                            "plan" => SubAgentType::Plan,
                            _ => SubAgentType::GeneralPurpose,
                        };

                        info!("[Agent] 启动子 Agent：{description}（类型：{agent_type_str}）");

                        emitter.emit(AgentEvent::SubAgentStarted {
                            id: &call.id,
                            description,
                            agent_type: agent_type_str,
                        });

                        pending_agents.push((
                            call.clone(),
                            sub_type,
                            prompt.to_string(),
                            run_in_background,
                        ));
                        continue;
                    }

                    // Plan 模式：plan_write/task_*/只读工具放行，写入/执行类工具直接拒绝
                    let is_plan_mode = self.agent_config.permission_mode == PermissionMode::Plan;
                    if is_plan_mode && self.needs_approval(&call.function.name) {
                        info!("Plan 模式：拒绝工具调用 {}", call.function.name);
                        self.history.push(ChatMessage::tool(
                            call.id.clone(),
                            format!(
                                "Plan 模式不允许执行此工具（{}）。当前只能读取文件、操作计划文件和任务列表。",
                                call.function.name
                            ),
                            true,
                        ));
                        continue;
                    }

                    let is_fw = self
                        .tool_registry
                        .get(&call.function.name)
                        .map(|t| t.is_file_writer())
                        .unwrap_or(false);

                    if is_fw && is_edit_mode {
                        // ── propose-then-apply 流程 ──
                        let args: Value = match serde_json::from_str(&call.function.arguments) {
                            Ok(a) => a,
                            Err(e) => {
                                self.history.push(ChatMessage::tool(
                                    call.id.clone(),
                                    format!("参数解析失败：{e}"),
                                    true,
                                ));
                                continue;
                            }
                        };

                        // Phase 1: dry_run 获取提议
                        let dry_ctx = ToolContext {
                            workspace_root: self.workspace_root.clone(),
                            timeout_ms: self.agent_config.tool_timeout_ms,
                            dry_run: true,
                        };
                        let dry_result = self
                            .tool_registry
                            .execute(&call.function.name, dry_ctx, args.clone())
                            .await;

                        if dry_result.is_error {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                dry_result.content,
                                true,
                            ));
                            continue;
                        }

                        // 解析提议
                        let Some(pending_change) = PendingFileChange::from_dry_run(
                            call.function.name.clone(),
                            &dry_result.content,
                        ) else {
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                format!("解析提议失败：{}", dry_result.content),
                                true,
                            ));
                            continue;
                        };

                        // Phase 2: 等待用户审查（走统一审批通道，附带 diff）
                        if self
                            .request_approval(
                                &call.function.name,
                                &args,
                                Some(pending_change.to_diff()),
                                emitter.clone(),
                            )
                            .await
                        {
                            pending_file_changes.insert(call.id.clone(), pending_change);
                            approved_calls.push(call.clone());
                        } else {
                            info!("用户拒绝了文件修改：{}", call.function.name);
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                format!("用户拒绝了对此文件的修改：{}", pending_change.path),
                                true,
                            ));
                        }
                    } else if self.needs_approval(&call.function.name) {
                        let args = Self::parse_tool_args(call);
                        if !self
                            .request_approval(&call.function.name, &args, None, emitter.clone())
                            .await
                        {
                            info!("用户拒绝了工具调用：{}", call.function.name);
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                "用户拒绝了此工具调用".into(),
                                true,
                            ));
                            continue;
                        }
                        approved_calls.push(call.clone());
                    } else {
                        if is_fw {
                            let args = Self::parse_tool_args(call);
                            let dry_ctx = ToolContext {
                                workspace_root: self.workspace_root.clone(),
                                timeout_ms: self.agent_config.tool_timeout_ms,
                                dry_run: true,
                            };
                            let dry_result = self
                                .tool_registry
                                .execute(&call.function.name, dry_ctx, args)
                                .await;
                            if !dry_result.is_error {
                                if let Some(change) = PendingFileChange::from_dry_run(
                                    call.function.name.clone(),
                                    &dry_result.content,
                                ) {
                                    pending_file_changes.insert(call.id.clone(), change);
                                }
                            }
                        }
                        approved_calls.push(call.clone());
                    }
                }

                // 普通工具并行 futures
                type ToolFuture<'a> = std::pin::Pin<
                    Box<
                        dyn std::future::Future<
                                Output = (
                                    crate::llm::types::ToolCall,
                                    Result<crate::tools::ToolOutput, String>,
                                ),
                            > + Send
                            + 'a,
                    >,
                >;
                let mut all_futures: Vec<ToolFuture<'_>> = Vec::new();

                for call in &approved_calls {
                    let call = call.clone();
                    let cancel = cancel.clone();
                    let workspace = workspace.clone();
                    let registry = registry.clone();
                    let emitter = emitter.clone();
                    let hook_dispatcher = self.hook_dispatcher.clone();
                    let llm_client = self.llm_client.clone();
                    let workspace_root = self.workspace_root.clone();

                    all_futures.push(Box::pin(async move {
                        if cancel.is_cancelled() {
                            return (call, Err("已取消".into()));
                        }
                        info!("[Agent] 执行工具：{}", call.function.name);
                        let args: Value = match serde_json::from_str(&call.function.arguments) {
                            Ok(a) => a,
                            Err(e) => return (call, Err(format!("参数解析失败：{e}"))),
                        };

                        // ── PreToolUse hook ──
                        {
                            let hook_ctx = HookContext::for_tool(
                                HookEvent::PreToolUse,
                                &call.function.name,
                                &args,
                                None,
                                false,
                                Some(&workspace_root),
                            );
                            let outcomes =
                                hook_dispatcher.dispatch(&hook_ctx, Some(&llm_client)).await;
                            for outcome in &outcomes {
                                if let HookOutcome::Block { reason } = outcome {
                                    return (
                                        call.clone(),
                                        Ok(crate::tools::ToolOutput {
                                            content: format!("PreToolUse hook 拒绝：{reason}"),
                                            is_error: true,
                                        }),
                                    );
                                }
                            }
                            for outcome in &outcomes {
                                if let HookOutcome::Context { content } = outcome {
                                    info!("PreToolUse hook 上下文：{}", content);
                                }
                            }
                        }

                        emitter.emit(AgentEvent::ToolCall {
                            id: &call.id,
                            name: &call.function.name,
                            arguments: &args,
                        });
                        let ctx = ToolContext {
                            workspace_root: workspace,
                            timeout_ms: timeout,
                            dry_run: false,
                        };
                        let start = Instant::now();
                        let mut result = registry.execute(&call.function.name, ctx, args).await;

                        // ── PostToolUse hook ──
                        {
                            let hook_ctx = HookContext::for_tool(
                                HookEvent::PostToolUse,
                                &call.function.name,
                                &serde_json::from_str(&call.function.arguments).unwrap_or_default(),
                                Some(&result.content),
                                result.is_error,
                                Some(&workspace_root),
                            );
                            let outcomes =
                                hook_dispatcher.dispatch(&hook_ctx, Some(&llm_client)).await;
                            for outcome in outcomes {
                                if let HookOutcome::Context { content } = outcome {
                                    result.content.push_str("\n\n[Hook] ");
                                    result.content.push_str(&content);
                                }
                            }
                        }

                        let dur = start.elapsed().as_millis() as u64;
                        if result.is_error {
                            warn!(
                                "工具 {} 执行失败 ({}ms)：{}",
                                call.function.name,
                                dur,
                                result.content.lines().next().unwrap_or(&result.content)
                            );
                        }
                        emitter.emit(AgentEvent::ToolResult {
                            id: &call.id,
                            name: &call.function.name,
                            content: &result.content,
                            is_error: result.is_error,
                            duration_ms: dur,
                        });
                        (call, Ok(result))
                    }));
                }

                type SubToolFuture<'a> = std::pin::Pin<
                    Box<
                        dyn std::future::Future<
                                Output = (
                                    crate::llm::types::ToolCall,
                                    Result<crate::tools::ToolOutput, String>,
                                ),
                            > + Send
                            + 'a,
                    >,
                >;
                let mut sub_futures: Vec<SubToolFuture<'_>> = Vec::new();
                for (call, sub_type, prompt, bg) in pending_agents {
                    let agent_type = sub_type;
                    let system_prompt = format!(
                        "{}\n\n{}\n\n## 当前任务\n{}",
                        self.agent_config.system_prompt,
                        agent_type.system_prompt_suffix(),
                        prompt,
                    );
                    let allowed = agent_type.allowed_tools();
                    let definitions = if allowed.is_empty() {
                        self.tool_registry.all_definitions()
                    } else {
                        self.tool_registry.filter(allowed).all_definitions()
                    };
                    let tool_defs: Vec<ToolDef> = Self::to_openai_tools(&definitions)
                        .into_iter()
                        .filter(|td| td.function.name != "agent")
                        .collect();

                    let mut sub_config = self.agent_config.clone();
                    sub_config.system_prompt = system_prompt;
                    sub_config.max_tool_rounds = self.agent_config.max_tool_rounds.min(15);
                    sub_config.permission_mode = PermissionMode::Auto;

                    let mut sub_pipeline = crate::agent::compaction::CompactionPipeline::new(3);
                    sub_pipeline
                        .add_layer(Box::new(crate::agent::compaction::SnipLayer::new(100_000)));
                    let sub_engine = AgentEngine {
                        conversation_id: Uuid::new_v4(),
                        llm_client: std::sync::Arc::clone(&self.llm_client),
                        tool_registry: std::sync::Arc::clone(&self.tool_registry),
                        agent_config: sub_config,
                        context_config: self.context_config.clone(),
                        state: AgentState::Idle,
                        history: Vec::new(),
                        cancellation_token: self.cancellation_token.clone(),
                        token_counter: TokenCounter::default(),
                        workspace_root: self.workspace_root.clone(),
                        pending_approval: self.pending_approval.clone(),
                        pending_question: self.pending_question.clone(),
                        pending_plan_review: self.pending_plan_review.clone(),
                        context_files: self.context_files.clone(),
                        mcp_manager: None,
                        hook_dispatcher: self.hook_dispatcher.clone(),
                        conversation_store: self.conversation_store.clone(),
                        compaction_pipeline: sub_pipeline,
                        is_sub_agent: true,
                    };

                    let call_id = call.id.clone();
                    let parent_emitter = emitter.clone();

                    if bg {
                        let conv_store = self.conversation_store.clone();
                        let conv_id = self.conversation_id;
                        let workspace = self.workspace_root.clone();
                        tokio::spawn(async move {
                            let result = Self::run_sub_agent_detached(
                                sub_engine,
                                prompt,
                                call_id.clone(),
                                parent_emitter.clone(),
                                tool_defs,
                            )
                            .await;

                            // 完整结果写入文件
                            let file_result =
                                save_agent_output(&workspace, &call_id, &result.output).await;

                            // 构建精简通知
                            let preview = truncate_for_notification(&result.output, 300);
                            let status = if result.is_error { "失败" } else { "完成" };
                            let file_instruction = match file_result {
                                Ok(path) => format!(
                                    "完整输出：{path}\n\n如需完整结果，使用 read_file 读取输出文件。"
                                ),
                                Err(e) => format!("（{e}）\n\n完整结果：\n{}", result.output),
                            };
                            let notification = format!(
                                "<task-notification>\n\
                                 后台子 Agent 已{status}。\n\
                                 工具调用：{} 次，耗时：{}ms\n\
                                 {file_instruction}\n\
                                 \n\
                                 预览：\n{preview}\n\
                                 </task-notification>",
                                result.tool_calls, result.elapsed_ms,
                            );

                            if let Some(store) = &conv_store {
                                let msg =
                                    crate::conversation::message::Message::user(&notification);
                                if let Err(e) = store.write().append_message(conv_id, msg) {
                                    tracing::warn!("后台 Agent 结果写入失败：{e}");
                                }
                            }

                            parent_emitter.emit(AgentEvent::SubAgentCompleted {
                                id: &call_id,
                                output: &result.output,
                                tool_calls: result.tool_calls,
                                elapsed_ms: result.elapsed_ms,
                            });
                        });
                        results_so_far.push((
                            call,
                            Ok(crate::tools::ToolOutput {
                                content:
                                    "后台子任务已启动。结果将在完成后以通知形式送达，无需轮询。"
                                        .into(),
                                is_error: false,
                            }),
                        ));
                    } else {
                        sub_futures.push(Box::pin(async move {
                            let result = Self::run_sub_agent_detached(
                                sub_engine,
                                prompt,
                                call_id.clone(),
                                parent_emitter.clone(),
                                tool_defs,
                            )
                            .await;
                            parent_emitter.emit(AgentEvent::SubAgentCompleted {
                                id: &call_id,
                                output: &result.output,
                                tool_calls: result.tool_calls,
                                elapsed_ms: result.elapsed_ms,
                            });
                            (
                                call,
                                Ok(crate::tools::ToolOutput {
                                    content: result.output,
                                    is_error: result.is_error,
                                }),
                            )
                        }));
                    }
                }
                let mut joined_sub = futures_util::future::join_all(sub_futures).await;
                let mut results = futures_util::future::join_all(all_futures).await;
                results.append(&mut joined_sub);
                results.append(&mut results_so_far);
                info!("[Agent] 工具执行完成，{} 个结果", results.len());

                let mut context_changed = false;
                for (call, outcome) in results {
                    match outcome {
                        Ok(result) => {
                            // 跟踪上下文文件
                            let args = Self::parse_tool_args(&call);
                            self.track_context_file(
                                &call.function.name,
                                &args,
                                &result.content,
                                result.is_error,
                            );
                            context_changed = true;

                            // Snip 压缩：截断过大的工具结果
                            let max_chars = self
                                .tool_registry
                                .get_metadata(&call.function.name)
                                .map(|m| m.max_result_size_chars)
                                .unwrap_or(100_000);
                            let snipped_content = if result.content.len() > max_chars {
                                crate::agent::compaction::SnipLayer::snip_result(
                                    &result.content,
                                    max_chars,
                                )
                            } else {
                                result.content.clone()
                            };

                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                snipped_content,
                                result.is_error,
                            ));
                            if !result.is_error {
                                if let Some(change) = pending_file_changes.remove(&call.id) {
                                    applied_file_changes.push(change.into_record(call.id));
                                }
                            }
                            tool_calls_count += 1;
                        }
                        Err(err) => {
                            self.history.push(ChatMessage::tool(call.id, err, true));
                        }
                    }
                }

                if context_changed {
                    if let Ok(files) = self.context_files.read() {
                        emitter.emit(AgentEvent::ContextUpdated(&files));
                    }
                }

                // 继续循环（观察 → 思考）
                continue;
            }

            // ── 无工具调用：最终回复 ──
            if full_text.is_empty() {
                full_text = "（模型未返回文本内容）".into();
            }
            return self.finish_run(
                &full_text,
                &reasoning_content,
                &total_usage,
                final_usage.as_ref(),
                tool_calls_count,
                compaction_count,
                run_history_start,
                applied_file_changes,
                start,
                emitter.clone(),
            );
        }

        // 达到最大轮次，返回当前历史中最后的回复
        let last_text = self
            .history
            .iter()
            .rev()
            .find(|m| m.role == crate::llm::types::Role::Assistant && m.content.is_some())
            .and_then(|m| m.content.clone())
            .unwrap_or_else(|| "已达到最大工具调用轮次，但未能获得最终回复。".into());

        self.finish_run(
            &last_text,
            &reasoning_content,
            &total_usage,
            Some(&total_usage),
            tool_calls_count,
            compaction_count,
            run_history_start,
            applied_file_changes,
            start,
            emitter.clone(),
        )
    }

    /// 构建 RunSummary，发送完成事件，记录日志（正常完成和最大轮次共用）
    fn finish_run(
        &mut self,
        final_text: &str,
        reasoning_content: &str,
        round_usage: &TokenUsage,
        message_usage: Option<&TokenUsage>,
        tool_calls_count: u32,
        compaction_count: u32,
        run_history_start: usize,
        file_changes: Vec<FileChangeRecord>,
        start: Instant,
        emitter: std::sync::Arc<dyn EventEmitter + Send + Sync>,
    ) -> Result<RunSummary, AgentError> {
        self.history.push(if reasoning_content.is_empty() {
            ChatMessage::assistant(final_text)
        } else {
            ChatMessage::assistant_with_reasoning(final_text, reasoning_content)
        });

        let (ctx_total, breakdown) = self.compute_context_stats();
        let metrics = self.compute_run_metrics(run_history_start, compaction_count, None);
        let summary = RunSummary {
            conversation_id: self.conversation_id,
            final_message: final_text.to_string(),
            round_usage: round_usage.clone(),
            context_tokens: ctx_total,
            token_breakdown: breakdown,
            context_window_size: self.context_config.window_size,
            elapsed_ms: start.elapsed().as_millis() as u64,
            tool_calls_count,
            metrics,
            file_changes: file_changes.clone(),
        };

        emitter.emit(AgentEvent::Message {
            content: final_text,
            usage: message_usage,
            file_changes: &file_changes,
        });
        emitter.emit(AgentEvent::Done(&summary));

        self.state = AgentState::Done {
            elapsed_ms: summary.elapsed_ms,
        };
        emitter.emit(AgentEvent::StateChanged("idle"));

        info!(
            "Agent 运行完成：{} 个工具调用，api {} tokens，context {} tokens，{}ms",
            summary.tool_calls_count,
            summary.round_usage.total_tokens,
            summary.context_tokens,
            summary.elapsed_ms
        );

        Ok(summary)
    }

    fn compute_run_metrics(
        &self,
        run_history_start: usize,
        compaction_count: u32,
        error_type: Option<String>,
    ) -> RunMetrics {
        let mut metrics = RunMetrics {
            compaction_count,
            error_type,
            ..RunMetrics::default()
        };

        for msg in self.history.iter().skip(run_history_start) {
            if msg.role != crate::llm::types::Role::Tool {
                continue;
            }
            if msg
                .content
                .as_deref()
                .is_some_and(|content| content.starts_with("[工具执行错误]"))
            {
                metrics.tool_error_count += 1;
            } else {
                metrics.tool_success_count += 1;
            }
        }

        metrics
    }

    /// 调用 LLM 生成对话摘要
    ///
    /// 将早期对话内容压缩为结构化摘要，保留关键上下文供后续轮次使用。
    /// 参考 cc-haha 的 autocompact 设计：摘要需包含任务目标、已做操作、
    /// 涉及文件、关键决策、待解决问题，以便 Agent 无间断继续工作。
    async fn generate_summary(&self, messages: &[ChatMessage]) -> Result<String, AgentError> {
        let system_prompt = "\
你是对话压缩助手。你的任务是把一段 AI 编程助手的对话历史压缩为结构化摘要，\
使后续的 Agent 无需看到原始消息就能继续工作。\n\
\n\
摘要必须包含以下内容：\n\
1. 用户任务：用户最初要做什么（1 句话）\n\
2. 已完成：Agent 做了哪些操作（读/写/编辑了哪些文件、执行了什么命令、结果如何）\n\
3. 关键发现：代码分析中的重要发现、bug 原因、架构决策\n\
4. 待处理：尚未完成的事项、需要后续跟进的问题\n\
\n\
格式：用紧凑的结构化文本输出，每个部分用 `- ` 开头。不要加\"摘要：\"前缀，不要解释。\n\
总字数控制在 200 字以内。";

        let mut summary_msgs = vec![ChatMessage::system(system_prompt)];
        summary_msgs.extend_from_slice(messages);

        let response = self
            .llm_client
            .chat(&summary_msgs, None, Some(512), Some(0.1), None)
            .await?;

        let text = response
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .unwrap_or_else(|| "[摘要生成失败]".into());

        Ok(text)
    }

    /// 如果需要，压缩对话历史
    async fn compact_if_needed(
        &mut self,
        emitter: std::sync::Arc<dyn EventEmitter + Send + Sync>,
    ) -> Result<u32, AgentError> {
        let mut compaction_count = 0;
        let total_tokens = self.token_counter.count_messages(&self.history);
        let caps = DeepSeekModelCapabilities::for_model(self.llm_client.model());
        let threshold =
            self.context_config.window_size * caps.compaction_threshold_percent / 100;

        // 运行多层次压缩管道（snip 等轻量层始终适用）
        {
            let ctx = crate::agent::compaction::CompactionContext {
                current_tokens: total_tokens,
                window_size: self.context_config.window_size,
                keep_recent: self.context_config.keep_recent_messages,
            };
            let results = self
                .compaction_pipeline
                .compact(&mut self.history, &ctx)
                .await;
            for r in &results {
                if r.did_compact {
                    debug!("CompactionPipeline: {}", r.description);
                }
            }
            // Reset circuit breaker if any layer succeeded
            if results.iter().any(|r| r.did_compact) {
                self.compaction_pipeline.breaker().reset();
                compaction_count += results.iter().filter(|r| r.did_compact).count() as u32;
            }
        }

        if total_tokens < threshold {
            return Ok(compaction_count);
        }

        debug!("触发上下文压缩：{total_tokens} tokens，阈值 {threshold} tokens");
        emitter.emit(AgentEvent::Compacting {
            current_tokens: total_tokens,
            threshold,
        });

        match self.context_config.compaction_strategy {
            CompactionStrategy::TruncateWithNotice => {
                info!("正在通过 LLM 生成对话摘要...");
                let keep = self
                    .context_config
                    .keep_recent_messages
                    .min(self.history.len().saturating_sub(2));

                // 收集要摘要的消息（跳过系统提示词和工具结果）
                let system_msg = self
                    .history
                    .first()
                    .filter(|m| m.role == crate::llm::types::Role::System)
                    .cloned();
                let mut tool_msgs: Vec<ChatMessage> = Vec::new();
                let mut to_summarize: Vec<ChatMessage> = Vec::new();

                // 找到分界线：跳过系统提示词，收集工具结果
                let skip_system = if system_msg.is_some() { 1 } else { 0 };
                let summary_end = self.history.len().saturating_sub(keep);

                for (i, msg) in self.history.iter().enumerate().skip(skip_system) {
                    if i >= summary_end {
                        break;
                    }
                    if msg.role == crate::llm::types::Role::Tool {
                        tool_msgs.push(msg.clone());
                    } else {
                        to_summarize.push(msg.clone());
                    }
                }

                // 收集最近的 keep 条消息
                let recent: Vec<_> = self
                    .history
                    .iter()
                    .skip(self.history.len().saturating_sub(keep))
                    .cloned()
                    .collect();

                if to_summarize.len() < 2 {
                    // 消息太少不值得摘要，跳过
                    info!("消息太少，跳过 LLM 摘要");
                    emitter.emit(AgentEvent::Compacted(total_tokens));
                    return Ok(compaction_count);
                }

                let summary_text = match self.generate_summary(&to_summarize).await {
                    Ok(s) => s,
                    Err(e) => {
                        warn!("LLM 摘要生成失败：{e}，使用占位摘要");
                        format!(
                            "[对话历史摘要：已省略 {} 条早期消息以节省上下文空间。]",
                            to_summarize.len()
                        )
                    }
                };

                // 重建历史：系统提示词 + 压缩标记 + 摘要 + 工具结果 + 最近消息
                self.history.clear();
                if let Some(sys) = system_msg {
                    self.history.push(sys);
                }
                // 清晰标记压缩边界，告知模型这是自动摘要
                self.history.push(ChatMessage::user(format!(
                    "[上下文压缩] 以下是对之前对话的自动摘要。关键信息已保留，\
                    你可以继续工作，无需回顾已省略的消息。\n\n{summary_text}"
                )));
                // 保留工具结果（含具体数据），保证上下文连续性
                self.history.extend(tool_msgs);
                self.history.extend(recent);

                let new_tokens = self.token_counter.count_messages(&self.history);
                info!("上下文压缩完成：{total_tokens} → {new_tokens} tokens");
                emitter.emit(AgentEvent::Compacted(new_tokens));
                compaction_count += 1;
            }
            CompactionStrategy::DropOldest => {
                let keep = self
                    .context_config
                    .keep_recent_messages
                    .min(self.history.len().saturating_sub(2));
                let remove_count = self.history.len().saturating_sub(keep + 1);

                if remove_count > 0 {
                    // 保留系统消息（如果存在）
                    let system_msg = self.history.first().cloned();

                    // 收集删除范围内的 Tool 消息及其对应的 Assistant 消息
                    // API 要求 Tool 消息前必须有包含 tool_calls 的 Assistant 消息
                    let mut kept: Vec<usize> = Vec::new();
                    let remove_indices: Vec<usize> = (1..=remove_count).collect();

                    // 找到删除范围内所有 Tool 消息的索引
                    let tool_indices: Vec<usize> = remove_indices
                        .iter()
                        .filter(|&&i| {
                            i < self.history.len()
                                && self.history[i].role == crate::llm::types::Role::Tool
                        })
                        .copied()
                        .collect();

                    for tool_idx in &tool_indices {
                        // 向前查找包含对应 tool_call_id 的 Assistant 消息
                        let target_id = self.history[*tool_idx].tool_call_id.clone();
                        if let Some(target_id) = target_id {
                            // 从 tool 消息向前扫描，找包含匹配 tool_calls 的 Assistant
                            for j in (1..*tool_idx).rev() {
                                if self.history[j].role == crate::llm::types::Role::Assistant {
                                    if let Some(ref tc) = self.history[j].tool_calls {
                                        if tc.iter().any(|c| c.id == target_id) {
                                            kept.push(j);
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // 构建保留的排序索引
                    kept.extend(tool_indices);
                    kept.sort();
                    kept.dedup();

                    // 收集保留的消息
                    let mut preserved: Vec<_> = kept
                        .iter()
                        .filter_map(|&i| self.history.get(i).cloned())
                        .collect();

                    let recent: Vec<_> = self
                        .history
                        .iter()
                        .skip(self.history.len() - keep)
                        .cloned()
                        .collect();

                    self.history.clear();
                    if let Some(sys) = system_msg {
                        if sys.role == crate::llm::types::Role::System {
                            self.history.push(sys);
                        }
                    }
                    self.history.append(&mut preserved);
                    self.history.extend(recent);

                    debug!(
                        "上下文压缩完成（DropOldest）：剩余 {} 条消息",
                        self.history.len()
                    );
                    let new_tokens = self.token_counter.count_messages(&self.history);
                    emitter.emit(AgentEvent::Compacted(new_tokens));
                    compaction_count += 1;
                }
            }
        }

        Ok(compaction_count)
    }
}

fn enrich_bash_approval_args(args: &Value) -> Value {
    let Some(command) = args.get("command").and_then(|v| v.as_str()) else {
        return args.clone();
    };
    let mut enriched = args.clone();
    if let Value::Object(ref mut map) = enriched {
        let risk = BashTool::analyze_command(command);
        map.insert(
            "risk".to_string(),
            serde_json::to_value(risk).expect("serialize bash risk"),
        );
    }
    enriched
}

/// 子 Agent 事件转发器 — 将所有事件路由到父 emitter 的 emit_sub_agent
struct SubAgentEmitter {
    parent: std::sync::Arc<dyn EventEmitter + Send + Sync>,
    sub_agent_id: String,
}

impl EventEmitter for SubAgentEmitter {
    fn emit(&self, event: AgentEvent<'_>) {
        self.parent.emit_sub_agent(&self.sub_agent_id, event);
    }
}

// ── 后台 Agent 辅助 ──

fn build_plan_mode_reminder(workspace: &std::path::Path) -> String {
    let plan_path = workspace.join(crate::prompts::PLAN_FILENAME);
    let exists = plan_path.exists();
    format!(
        "<system-reminder>\n\
         Plan mode is active. You MUST NOT make any edits (except the plan file), \
         run non-readonly tools, or make any changes to the system.\n\
         \n\
         ## Plan File Info\n\
         - 路径: {path}\n\
         - 状态: {status}\n\
         \n\
         ## Plan Workflow\n\
         \n\
         ### Phase 1: Initial Understanding\n\
         探索代码，理解现有实现模式。\
         使用 Explore agent 并行读文件（最多 3 个，一条消息多个 tool call）。\
         - 对已知文件的简单任务用 1 个 agent\
         - 涉及多个子系统时用 2-3 个 agent 并行探索\
         - 质量优先于数量——最多 3 个 agent\
         \n\
         ### Phase 2: Design\n\
         启动 Plan agent（至少 1 个）设计方案。\
         把 Phase 1 的探索结果作为上下文传给 agent。\
         \n\
         ### Phase 3: Review\n\
         读关键文件确认方案可行。用 ask_user_question 澄清不明确的点。\
         \n\
         ### Phase 4: Final Plan\n\
         写计划到 .open-agent-plan.md，必须包含：\
         - Context: 为什么需要此变更\
         - Recommended approach（只写推荐方案，不列举所有替代方案）\
         - Files to modify（文件路径，含计划修改方式）\
         - Existing functions to reuse（file:line 格式）\
         - Verification: 如何端到端验证变更\
         \n\
         ### Phase 5: ExitPlanMode\n\
         调用 exit_plan_mode 提交计划。\
         回合只能以 exit_plan_mode 或 ask_user_question 结束——\
         不要用普通文本问「方案可以吗」「这个计划行吗」。\
         不要把 exit_plan_mode 用于纯探索/研究任务。\
         \n\
         </system-reminder>",
        path = plan_path.display(),
        status = if exists { "已存在" } else { "不存在" },
    )
}

fn build_plan_mode_reentry_reminder(workspace: &std::path::Path) -> String {
    let plan_path = workspace.join(crate::prompts::PLAN_FILENAME);
    format!(
        "<system-reminder>\n\
         ## 重新进入 Plan 模式\n\n\
         计划文件已存在于 {path}。在开始新的规划前：\n\
         1. 读取已有计划文件，了解之前规划了什么\
         \n2. 根据用户当前请求做出判断：\
         \n   - 不同任务 → 覆盖旧计划，重新开始\
         \n   - 同一任务继续 → 修改已有计划，清除过时内容\
         \n3. 无论如何，在调用 exit_plan_mode 前一定要编辑计划文件\
         \n\n## Plan Workflow\n\
         1. 探索代码（Explore agent 并行，最多 3 个）\n\
         2. 设计方案（Plan agent，至少 1 个）\n\
         3. 评审方案（读关键文件，ask_user_question 澄清）\n\
         4. 写/更新计划文件\n\
         5. 调用 exit_plan_mode 提交审查\n\
         \n回合只能以 exit_plan_mode 或 ask_user_question 结束。\n\
         </system-reminder>",
        path = plan_path.display(),
    )
}

fn truncate_for_notification(text: &str, max_chars: usize) -> &str {
    if text.len() <= max_chars {
        return text;
    }
    let mut end = max_chars;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// 保存后台 Agent 完整输出到文件
async fn save_agent_output(
    workspace: &std::path::Path,
    agent_id: &str,
    output: &str,
) -> Result<String, String> {
    let dir = workspace.join(".open-agent").join("tasks");
    let _ = tokio::fs::create_dir_all(&dir).await;
    let path = dir.join(format!("{agent_id}.output"));
    tokio::fs::write(&path, output)
        .await
        .map(|()| path.display().to_string())
        .map_err(|e| format!("写入输出文件失败：{e}"))
}

// ── 简易事件发射器（用于测试）──

/// 不执行任何操作的事件发射器（用于测试或不需要事件的场景）
pub struct NoOpEmitter;

impl EventEmitter for NoOpEmitter {
    fn emit(&self, _event: AgentEvent<'_>) {}
}
