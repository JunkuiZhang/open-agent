//! Agent 引擎核心 — 思考-行动-观察循环的编排器。
//!
//! 负责：构建 LLM 请求 → 解析响应 → 执行工具 → 反馈结果 → 循环
//! 直到 LLM 返回纯文本回复、达到最大轮次或发生错误。

use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

use serde_json::Value;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use super::state::AgentState;
use crate::error::AgentError;
use crate::llm::client::LlmClient;
use crate::llm::token_counter::TokenCounter;
use crate::llm::types::{ChatMessage, TokenUsage, ToolDef};
use crate::tools::ToolRegistry;

/// 事件发射器 trait — 由上层（Tauri 或测试）实现
pub trait EventEmitter: Send + Sync {
    /// 开始思考
    fn emit_thinking(&self, request_id: &str, message_count: usize, tool_count: usize);
    /// 流式 token
    fn emit_token(&self, delta: &str);
    /// 工具调用开始
    fn emit_tool_call(&self, id: &str, name: &str, arguments: &Value);
    /// 工具执行完成
    fn emit_tool_result(&self, name: &str, content: &str, is_error: bool, duration_ms: u64);
    /// 助手最终文本回复
    fn emit_message(&self, content: &str, usage: Option<&TokenUsage>);
    /// 本轮生成完成
    fn emit_done(&self, usage: &TokenUsage);
    /// 发生错误
    fn emit_error(&self, message: &str, code: &str, recoverable: bool);
}

/// Agent 运行配置
#[derive(Debug, Clone)]
pub struct AgentConfig {
    /// 系统提示词
    pub system_prompt: String,
    /// 最大工具调用轮次
    pub max_tool_rounds: u32,
    /// 工具默认超时（毫秒）
    pub tool_timeout_ms: u64,
    /// 最大上下文 token 数
    pub context_window_size: usize,
    /// 压缩时保留的最近消息数
    pub keep_recent_messages: usize,
    /// 压缩策略
    pub compaction_strategy: CompactionStrategy,
}

/// 压缩策略
#[derive(Debug, Clone, PartialEq)]
pub enum CompactionStrategy {
    /// 对旧消息进行摘要
    Summary,
    /// 直接丢弃最旧的消息
    DropOldest,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            system_prompt: String::new(),
            max_tool_rounds: 25,
            tool_timeout_ms: 30_000,
            context_window_size: 64_000,
            keep_recent_messages: 20,
            compaction_strategy: CompactionStrategy::Summary,
        }
    }
}

/// Agent 运行结果
#[derive(Debug)]
pub struct RunSummary {
    /// 本轮对话 ID
    pub conversation_id: Uuid,
    /// 最终回复文本
    pub final_message: String,
    /// 总 token 用量
    pub total_usage: TokenUsage,
    /// 执行耗时（毫秒）
    pub elapsed_ms: u64,
    /// 执行的工具调用次数
    pub tool_calls_count: u32,
}

/// Agent 引擎 — 管理单次用户请求的完整生命周期
pub struct AgentEngine {
    /// 对话 ID
    conversation_id: Uuid,
    /// LLM 客户端
    llm_client: Arc<LlmClient>,
    /// 工具注册表
    tool_registry: Arc<ToolRegistry>,
    /// 引擎配置
    config: AgentConfig,
    /// 当前状态
    state: AgentState,
    /// 对话历史
    history: Vec<ChatMessage>,
    /// 取消令牌
    cancellation_token: CancellationToken,
    /// Token 计数器
    token_counter: TokenCounter,
}

impl AgentEngine {
    /// 创建新的 Agent 引擎
    pub fn new(
        llm_client: Arc<LlmClient>,
        tool_registry: Arc<ToolRegistry>,
        config: AgentConfig,
    ) -> Self {
        Self {
            conversation_id: Uuid::new_v4(),
            llm_client,
            tool_registry,
            config,
            state: AgentState::Idle,
            history: Vec::new(),
            cancellation_token: CancellationToken::new(),
            token_counter: TokenCounter::default(),
        }
    }

    /// 使用已有对话 ID 创建引擎（恢复对话）
    pub fn with_conversation(
        llm_client: Arc<LlmClient>,
        tool_registry: Arc<ToolRegistry>,
        config: AgentConfig,
        conversation_id: Uuid,
        history: Vec<ChatMessage>,
    ) -> Self {
        Self {
            conversation_id,
            llm_client,
            tool_registry,
            config,
            state: AgentState::Idle,
            history,
            cancellation_token: CancellationToken::new(),
            token_counter: TokenCounter::default(),
        }
    }

    /// 获取当前对话 ID
    pub fn conversation_id(&self) -> Uuid {
        self.conversation_id
    }

    /// 获取当前状态
    pub fn state(&self) -> &AgentState {
        &self.state
    }

    /// 获取取消令牌（用于外部取消）
    pub fn cancellation_token(&self) -> CancellationToken {
        self.cancellation_token.clone()
    }

    /// 获取对话历史
    pub fn history(&self) -> &[ChatMessage] {
        &self.history
    }

    /// 运行一条用户消息的完整处理流程
    ///
    /// 这是 Agentic Loop 的入口：接收用户消息，
    /// 反复执行思考-行动-观察循环，直到产生最终回复。
    pub async fn run(
        &mut self,
        user_message: String,
        emitter: &dyn EventEmitter,
    ) -> Result<RunSummary, AgentError> {
        let start = Instant::now();
        let mut total_usage = TokenUsage::default();
        let mut tool_calls_count = 0u32;

        // 添加系统提示词（如果尚未添加）
        if self.history.is_empty() || !matches!(self.history.first(), Some(msg) if msg.role == crate::llm::types::Role::System) {
            if !self.config.system_prompt.is_empty() {
                self.history.insert(0, ChatMessage::system(&self.config.system_prompt));
            }
        }

        // 追加用户消息
        self.history.push(ChatMessage::user(&user_message));

        // 获取可用工具定义
        let tool_defs = self.tool_registry.all_definitions();
        let tool_defs_openai: Vec<ToolDef> = tool_defs
            .iter()
            .map(|td| ToolDef {
                type_: "function".into(),
                function: crate::llm::types::ToolFunctionDef {
                    name: td.function.name.clone(),
                    description: td.function.description.clone(),
                    parameters: td.function.parameters.clone(),
                },
            })
            .collect();
        let tools = if tool_defs_openai.is_empty() {
            None
        } else {
            Some(tool_defs_openai)
        };

        // ── 思考-行动-观察循环 ──
        loop {
            // 检查取消
            if self.cancellation_token.is_cancelled() {
                self.state = AgentState::Error {
                    message: "操作已被取消".into(),
                    recoverable: false,
                };
                return Err(AgentError::Cancelled);
            }

            // 检查最大轮次
            let current_round = self.state.tool_round();
            if current_round >= self.config.max_tool_rounds {
                warn!("达到最大工具轮次限制 {}", self.config.max_tool_rounds);
                emitter.emit_error(
                    &format!("达到最大工具调用轮次（{}）", self.config.max_tool_rounds),
                    "max_rounds_exceeded",
                    false,
                );
                break;
            }

            // 压缩历史（如果需要）
            self.compact_if_needed()?;

            // ── 思考阶段 ──
            let request_id = Uuid::new_v4();
            self.state = AgentState::Thinking {
                request_id,
                start_time: Instant::now(),
                message_count: self.history.len(),
                tool_round: current_round + 1,
            };

            debug!(
                "发送 LLM 请求，{} 条消息，{} 个工具",
                self.history.len(),
                tools.as_ref().map(|t: &Vec<ToolDef>| t.len()).unwrap_or(0)
            );
            emitter.emit_thinking(
                &request_id.to_string(),
                self.history.len(),
                tools.as_ref().map(|t: &Vec<ToolDef>| t.len()).unwrap_or(0),
            );

            // 发送 LLM 请求
            let response = self
                .llm_client
                .chat(self.history.clone(), tools.clone(), None, None)
                .await
                .map_err(|e| {
                    self.state = AgentState::Error {
                        message: e.to_string(),
                        recoverable: matches!(e, crate::error::LlmError::RateLimited { .. }),
                    };
                    AgentError::Llm(e)
                })?;

            // 获取第一个 choice
            let choice = response.choices.into_iter().next().ok_or_else(|| {
                self.state = AgentState::Error {
                    message: "LLM 返回空响应".into(),
                    recoverable: true,
                };
                AgentError::Tool("LLM 返回空 choices 列表".into())
            })?;

            // 累计 token 用量
            if let Some(ref usage) = response.usage {
                total_usage.prompt_tokens += usage.prompt_tokens;
                total_usage.completion_tokens += usage.completion_tokens;
                total_usage.total_tokens += usage.total_tokens;
            }

            let has_tool_calls = choice.message.tool_calls.as_ref()
                .map(|tc| !tc.is_empty())
                .unwrap_or(false);

            if has_tool_calls {
                // ── 行动阶段（有工具调用）──
                let tool_calls = choice.message.tool_calls.unwrap();
                let mut assistant_content = choice.message.content.clone();

                // 如果有思考文本，先记录
                if let Some(ref text) = assistant_content {
                    if !text.is_empty() {
                        emitter.emit_token(text);
                    }
                }

                // 记录 Assistant 消息（含工具调用）
                self.history.push(ChatMessage::assistant_with_tools(
                    assistant_content.take(),
                    tool_calls.clone(),
                ));

                for call in &tool_calls {
                    if self.cancellation_token.is_cancelled() {
                        return Err(AgentError::Cancelled);
                    }

                    // 解析工具参数
                    let args: Value = match serde_json::from_str(&call.function.arguments) {
                        Ok(a) => a,
                        Err(e) => {
                            let err_msg = format!("工具参数解析失败：{e}");
                            self.history.push(ChatMessage::tool(
                                call.id.clone(),
                                err_msg.clone(),
                                true,
                            ));
                            emitter.emit_tool_result(&call.function.name, &err_msg, true, 0);
                            continue;
                        }
                    };

                    // 状态切换
                    let tool_start = Instant::now();
                    self.state = AgentState::ExecutingTool {
                        tool_call_id: call.id.clone(),
                        tool_name: call.function.name.clone(),
                        tool_round: current_round + 1,
                        start_time: tool_start,
                    };

                    debug!("执行工具：{}", call.function.name);
                    emitter.emit_tool_call(&call.id, &call.function.name, &args);

                    // 执行工具
                    let result = self.tool_registry.execute(&call.function.name, args).await;
                    let duration_ms = tool_start.elapsed().as_millis() as u64;

                    emitter.emit_tool_result(
                        &call.function.name,
                        &result.content,
                        result.is_error,
                        duration_ms,
                    );

                    debug!(
                        "工具 {} 执行完成，耗时 {}ms，is_error={}",
                        call.function.name, duration_ms, result.is_error
                    );

                    // 追加工具结果到历史
                    self.history.push(ChatMessage::tool(
                        call.id.clone(),
                        result.content.clone(),
                        result.is_error,
                    ));

                    tool_calls_count += 1;
                }

                // 继续循环（观察 → 思考）
                continue;
            }

            // ── 无工具调用：最终回复 ──
            let final_text = choice.message.content.unwrap_or_default();

            self.history.push(ChatMessage::assistant(&final_text));

            emitter.emit_message(&final_text, response.usage.as_ref());
            emitter.emit_done(&total_usage);

            self.state = AgentState::Done {
                elapsed_ms: start.elapsed().as_millis() as u64,
            };

            let summary = RunSummary {
                conversation_id: self.conversation_id,
                final_message: final_text,
                total_usage: total_usage.clone(),
                elapsed_ms: start.elapsed().as_millis() as u64,
                tool_calls_count,
            };

            info!(
                "Agent 运行完成：{} 个工具调用，{} tokens，{}ms",
                summary.tool_calls_count, summary.total_usage.total_tokens, summary.elapsed_ms
            );

            return Ok(summary);
        }

        // 达到最大轮次，返回当前历史中最后的回复
        let last_text = self
            .history
            .iter()
            .rev()
            .find(|m| m.role == crate::llm::types::Role::Assistant && m.content.is_some())
            .and_then(|m| m.content.clone())
            .unwrap_or_else(|| "已达到最大工具调用轮次，但未能获得最终回复。".into());

        self.history.push(ChatMessage::assistant(&last_text));
        emitter.emit_message(&last_text, Some(&total_usage));
        emitter.emit_done(&total_usage);

        self.state = AgentState::Done {
            elapsed_ms: start.elapsed().as_millis() as u64,
        };

        Ok(RunSummary {
            conversation_id: self.conversation_id,
            final_message: last_text,
            total_usage,
            elapsed_ms: start.elapsed().as_millis() as u64,
            tool_calls_count,
        })
    }

    /// 如果需要，压缩对话历史
    fn compact_if_needed(&mut self) -> Result<(), AgentError> {
        let total_tokens = self.token_counter.count_messages(&self.history);
        let threshold = self.config.context_window_size * 80 / 100; // 80% 触发压缩

        if total_tokens < threshold {
            return Ok(());
        }

        debug!(
            "触发上下文压缩：{} tokens，阈值 {} tokens",
            total_tokens, threshold
        );

        match self.config.compaction_strategy {
            CompactionStrategy::Summary => {
                // 简化版：对最旧的非系统消息进行截断
                // 完整摘要实现需要额外的 LLM 调用
                let keep = self.config.keep_recent_messages.min(self.history.len().saturating_sub(2));
                let remove_count = self.history.len().saturating_sub(keep + 1); // +1 for system prompt

                if remove_count > 0 {
                    // 保留系统消息和最近的 keep 条消息
                    let system_msg = self.history.first().cloned();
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
                    // 插入摘要消息
                    self.history.push(ChatMessage::user(format!(
                        "[对话历史摘要：已省略 {remove_count} 条早期消息以节省上下文空间。以下是最近的对话内容：]"
                    )));
                    self.history.extend(recent);

                    debug!(
                        "上下文压缩完成：移除了 {remove_count} 条消息，剩余 {} 条",
                        self.history.len()
                    );
                }
            }
            CompactionStrategy::DropOldest => {
                let keep = self.config.keep_recent_messages.min(self.history.len().saturating_sub(2));
                let remove_count = self.history.len().saturating_sub(keep + 1);

                if remove_count > 0 {
                    // 保留系统消息（如果存在）
                    let system_msg = self.history.first().cloned();
                    // 保留工具结果消息（工具结果对推理至关重要）
                    let mut tool_messages: Vec<_> = self
                        .history
                        .iter()
                        .skip(1)
                        .take(remove_count)
                        .filter(|m| m.role == crate::llm::types::Role::Tool)
                        .cloned()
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
                    self.history.extend(tool_messages.drain(..));
                    self.history.extend(recent);

                    debug!(
                        "上下文压缩完成（DropOldest）：剩余 {} 条消息",
                        self.history.len()
                    );
                }
            }
        }

        Ok(())
    }
}

// ── 简易事件发射器（用于测试）──

/// 不执行任何操作的事件发射器（用于测试或不需要事件的场景）
pub struct NoOpEmitter;

impl EventEmitter for NoOpEmitter {
    fn emit_thinking(&self, _request_id: &str, _message_count: usize, _tool_count: usize) {}
    fn emit_token(&self, _delta: &str) {}
    fn emit_tool_call(&self, _id: &str, _name: &str, _arguments: &Value) {}
    fn emit_tool_result(&self, _name: &str, _content: &str, _is_error: bool, _duration_ms: u64) {}
    fn emit_message(&self, _content: &str, _usage: Option<&TokenUsage>) {}
    fn emit_done(&self, _usage: &TokenUsage) {}
    fn emit_error(&self, _message: &str, _code: &str, _recoverable: bool) {}
}
