//! 项目上下文感知模块。
//!
//! 提供项目结构扫描、Git 状态读取和上下文注入功能。
//! 使 LLM 能够感知当前项目的代码结构和版本控制状态。

pub mod context;
pub mod git;
pub mod scanner;
