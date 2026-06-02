//! Hooks 系统模块。
//!
//! 在 Agent 生命周期关键节点自动触发用户自定义逻辑。
//! 支持 command（shell 命令）和 prompt（LLM 审查）两种 Hook 类型。

pub mod dispatcher;
pub mod executors;
pub mod types;

pub use dispatcher::HookDispatcher;
pub use types::{
    HookContext, HookDefinition, HookEvent, HookOutcome, HookType, HooksConfig, load_project_hooks,
};
