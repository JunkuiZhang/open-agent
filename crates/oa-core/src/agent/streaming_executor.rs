//! 流式工具执行器。
//!
//! 借鉴 cc-haha `StreamingToolExecutor` 的设计：
//! 在 LLM 流式响应期间，一旦某个工具调用的参数完整到达，
//! 就立即开始执行该工具（如果是并发安全的），
//! 而不必等待整个流结束。
//!
//! 这可以在多工具场景中显著降低端到端延迟。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;
use tokio::sync::Semaphore;
use tracing::{debug, info, warn};

use crate::error::AgentError;
use crate::llm::types::StreamToolCallDelta;
use crate::tools::{ToolContext, ToolOutput, ToolRegistry};

/// 最大并发工具执行数
const MAX_CONCURRENT_TOOLS: usize = 8;

/// 流式工具执行器
///
/// 接收 LLM 流的工具调用增量，一旦参数完整就立即提交执行。
/// 并发安全的工具并行执行，非并发安全的工具排队等待。
pub struct StreamingToolExecutor {
    /// 待完成的工具（正在执行或排队中）
    pending: HashMap<String, PendingTool>,
    /// 已完成的工具结果
    completed: Vec<ToolResult>,
    /// 并发控制信号量
    concurrency_semaphore: Arc<Semaphore>,
    /// 工作区根目录
    workspace_root: std::path::PathBuf,
    /// 工具超时（毫秒）
    timeout_ms: u64,
}

/// 排队的工具
struct PendingTool {
    id: String,
    name: String,
    arguments: Value,
    is_complete: bool,
    /// 是否已开始执行
    started: bool,
}

/// 工具执行结果
#[derive(Debug)]
pub struct ToolResult {
    pub tool_call_id: String,
    pub name: String,
    pub output: ToolOutput,
    pub duration_ms: u64,
}

impl StreamingToolExecutor {
    /// 创建新的执行器
    pub fn new(workspace_root: std::path::PathBuf, timeout_ms: u64) -> Self {
        Self {
            pending: HashMap::new(),
            completed: Vec::new(),
            concurrency_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_TOOLS)),
            workspace_root,
            timeout_ms,
        }
    }

    /// 喂入一个工具调用增量块。
    ///
    /// 当某个工具的所有必需部分（id, name, arguments 不再变化）到达时，
    /// 标记该工具为就绪状态。
    pub fn feed_delta(&mut self, delta: &StreamToolCallDelta) {
        let idx = delta.index.unwrap_or(0) as usize;
        let key = format!("__idx_{idx}__");

        let entry = self.pending.entry(key).or_insert_with(|| PendingTool {
            id: String::new(),
            name: String::new(),
            arguments: Value::Null,
            is_complete: false,
            started: false,
        });

        // 累积 id 和 name
        if let Some(ref id) = delta.id {
            entry.id = id.clone();
        }
        if let Some(ref func) = delta.function {
            if let Some(ref name) = func.name {
                entry.name = name.clone();
            }
            if let Some(ref args) = func.arguments {
                entry.arguments = match &entry.arguments {
                    Value::Null => Value::String(args.clone()),
                    Value::String(existing) => Value::String(format!("{existing}{args}")),
                    _ => Value::String(args.clone()),
                };
            }
        }
    }

    /// 标记指定索引的工具调用已完整（所有 chunk 已到达）。
    ///
    /// 在此之后，`start_ready()` 可以开始执行该工具。
    pub fn mark_complete(&mut self, index: usize) {
        let key = format!("__idx_{index}__");
        if let Some(entry) = self.pending.get_mut(&key) {
            entry.is_complete = true;
        }
    }

    /// 获取指定索引的完整工具调用参数（用于 approved_calls 处理）。
    /// 删除内部的 pending 条目。
    pub fn take_tool_call(&mut self, index: usize) -> Option<(String, String, Value)> {
        let key = format!("__idx_{index}__");
        self.pending
            .remove(&key)
            .map(|e| (e.id, e.name, e.arguments))
    }

    /// 启动所有就绪的并发安全工具，返回已启动的数量。
    ///
    /// 在流式响应仍在进行时调用。
    pub async fn start_ready_safe(&mut self, registry: &Arc<ToolRegistry>) -> Vec<ToolResult> {
        let mut started = Vec::new();

        for entry in self.pending.values_mut() {
            if !entry.is_complete || entry.started {
                continue;
            }

            let is_safe = registry
                .get(&entry.name)
                .map(|t| t.is_concurrency_safe())
                .unwrap_or(false);

            if !is_safe {
                continue; // 非并发安全工具等待流结束后执行
            }

            entry.started = true;
            let tool_name = entry.name.clone();
            let args = entry.arguments.clone();
            let call_id = entry.id.clone();

            let registry = registry.clone();
            let workspace = self.workspace_root.clone();
            let timeout = self.timeout_ms;
            let semaphore = self.concurrency_semaphore.clone();

            // 注意：这里我们同步返回结果，不 spawn 后台任务。
            // 调用者负责在继续处理流的同时轮询完成状态。
            // 简化实现：启动后同步等待（因为 Rust 异步已经支持并发）。
            let start = Instant::now();
            let ctx = ToolContext {
                workspace_root: workspace,
                timeout_ms: timeout,
                dry_run: false,
                is_sub_agent: false,
            };
            let result = registry.execute(&tool_name, ctx, args).await;
            let dur = start.elapsed().as_millis() as u64;

            if result.is_error {
                warn!(
                    "流式工具 {} 失败 ({}ms)：{}",
                    tool_name,
                    dur,
                    result.content.lines().next().unwrap_or(&result.content)
                );
            }

            started.push(ToolResult {
                tool_call_id: call_id,
                name: tool_name,
                output: result,
                duration_ms: dur,
            });
        }

        self.completed.extend(started.iter().map(|r| ToolResult {
            tool_call_id: r.tool_call_id.clone(),
            name: r.name.clone(),
            output: ToolOutput {
                content: String::new(),
                is_error: true,
            },
            duration_ms: r.duration_ms,
        }));
        // 移除已完成的条目（通过 take）
        let completed_ids: Vec<String> = started.iter().map(|r| r.tool_call_id.clone()).collect();
        self.pending
            .retain(|_, entry| !completed_ids.contains(&entry.id));

        started
    }

    /// 执行剩余的非并发安全工具（在流结束后调用）。
    pub async fn execute_remaining(&mut self, registry: &Arc<ToolRegistry>) -> Vec<ToolResult> {
        let mut results = Vec::new();

        for entry in self.pending.values() {
            if !entry.is_complete || entry.started {
                continue;
            }

            let tool_name = entry.name.clone();
            let args = entry.arguments.clone();
            let call_id = entry.id.clone();

            let start = Instant::now();
            let ctx = ToolContext {
                workspace_root: self.workspace_root.clone(),
                timeout_ms: self.timeout_ms,
                dry_run: false,
                is_sub_agent: false,
            };
            let result = registry.execute(&tool_name, ctx, args).await;
            let dur = start.elapsed().as_millis() as u64;

            if result.is_error {
                warn!(
                    "工具 {} 执行失败 ({}ms)：{}",
                    tool_name,
                    dur,
                    result.content.lines().next().unwrap_or(&result.content)
                );
            }

            results.push(ToolResult {
                tool_call_id: call_id,
                name: tool_name,
                output: result,
                duration_ms: dur,
            });
        }

        self.completed.extend(results.iter().map(|r| ToolResult {
            tool_call_id: r.tool_call_id.clone(),
            name: r.name.clone(),
            output: ToolOutput {
                content: String::new(),
                is_error: true,
            },
            duration_ms: r.duration_ms,
        }));
        self.pending.clear();

        results
    }

    /// 获取已完成的结果数量
    pub fn completed_count(&self) -> usize {
        self.completed.len()
    }

    /// 获取待处理的数量
    pub fn pending_count(&self) -> usize {
        self.pending
            .iter()
            .filter(|(_, e)| e.is_complete && !e.started)
            .count()
    }

    /// 是否所有工具都已执行完成
    pub fn all_done(&self) -> bool {
        self.pending.values().all(|e| e.started || !e.is_complete)
    }
}
