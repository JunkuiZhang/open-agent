//! 系统提示词模块。
//!
//! 各提示词以 `include_str!` 编译时嵌入，无需运行时文件 I/O。
//! 提供 `SystemPromptBuilder` 用于运行时组装可缓存的 prompt sections。

pub mod builder;
pub mod section;

/// Plan 模式下的系统提示词
pub const PLAN_PROMPT: &str = include_str!("plan.md");

/// 记忆系统使用说明
pub const MEMORY_PROMPT: &str = include_str!("memory.md");

/// Plan 模式下的计划文件名
pub const PLAN_FILENAME: &str = ".open-agent-plan.md";
