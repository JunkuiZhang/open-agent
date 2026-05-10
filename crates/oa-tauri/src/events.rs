//! Tauri 事件发射辅助函数。
//!
//! 提供事件名称常量。实际事件发射由 state.rs 中的
//! TauriEventEmitter 实现 EventEmitter trait 完成。

/// Agent 开始思考
pub const EVENT_THINKING: &str = "agent:thinking";
/// 流式 token
pub const EVENT_TOKEN: &str = "agent:token";
/// 工具调用开始
pub const EVENT_TOOL_CALL: &str = "agent:tool_call";
/// 工具执行完成
pub const EVENT_TOOL_RESULT: &str = "agent:tool_result";
/// 助手最终文本回复
pub const EVENT_MESSAGE: &str = "agent:message";
/// 本轮生成完成
pub const EVENT_DONE: &str = "agent:done";
/// 发生错误
pub const EVENT_ERROR: &str = "agent:error";
/// 推理/思考内容
pub const EVENT_REASONING: &str = "agent:reasoning";
/// 工具需要审批
pub const EVENT_APPROVAL_NEEDED: &str = "agent:approval_needed";
/// 开始压缩
pub const EVENT_COMPACTING: &str = "agent:compacting";
/// 压缩完成
pub const EVENT_COMPACTED: &str = "agent:compacted";
/// Agent 状态变更
pub const EVENT_STATE_CHANGED: &str = "agent:state_changed";
/// 上下文文件列表变更
pub const EVENT_CONTEXT_UPDATED: &str = "context:updated";
/// 计划文件已更新
pub const EVENT_PLAN_UPDATED: &str = "plan:updated";
/// 计划等待审查
pub const EVENT_PLAN_REVIEW: &str = "plan:review";
/// 工作空间变更
pub const EVENT_WORKSPACE_CHANGED: &str = "workspace:changed";
/// 子 Agent 已启动
pub const EVENT_SUB_AGENT_STARTED: &str = "agent:sub-agent-started";
/// 子 Agent 已完成
pub const EVENT_SUB_AGENT_COMPLETED: &str = "agent:sub-agent-completed";
/// 子 Agent 内部事件（工具调用/结果等，带 subAgentId 前缀）
pub const EVENT_SUB_AGENT_EVENT: &str = "agent:sub-agent-event";
