//! Tauri IPC 命令处理器模块。
//!
//! 所有前端通过 invoke() 调用的命令都在此模块中定义。

pub mod chat;
pub mod config;
pub mod project;
pub mod system;
pub mod tools;
pub mod workspace;
