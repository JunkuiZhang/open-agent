//! Agent 状态机。
//!
//! 定义 Agent 在运行过程中的所有可能状态及其转换规则。
//!
//! 状态流转：Idle → Thinking → ExecutingTool → Responding → Done / Error
