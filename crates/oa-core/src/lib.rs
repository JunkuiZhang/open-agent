//! Open-Agent 核心逻辑库。
//!
//! 此 crate 不依赖 Tauri，可脱离桌面环境单独测试。
//! 提供 Agent 引擎、LLM 客户端、工具系统、项目上下文感知、
//! 对话管理和配置管理等功能。

pub mod agent;
pub mod config;
pub mod conversation;
pub mod error;
pub mod hooks;
pub mod llm;
pub mod mcp;
pub mod memory;
pub mod project;
pub mod prompts;
pub mod skills;
pub mod tools;
/// 跨平台获取用户家目录
pub fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
        .map(Into::into)
}

#[cfg(test)]
pub fn test_send() {
    fn assert_send<T: Send>() {}
    assert_send::<crate::agent::engine::AgentEngine>();
}
