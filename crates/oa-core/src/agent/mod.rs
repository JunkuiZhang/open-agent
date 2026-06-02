//! Agent 引擎模块。
//!
//! 实现思考-行动-观察（Think-Act-Observe）循环，
//! 这是 Open-Agent 的核心工作流程。

pub mod approval;
pub mod compaction;
pub mod engine;
pub mod state;
pub mod streaming_executor;
pub mod sub_agent;
