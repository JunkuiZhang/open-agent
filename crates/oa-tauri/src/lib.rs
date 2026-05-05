//! Tauri 应用构建器。
//!
//! 负责：初始化 AppState、注册所有命令处理器、配置日志系统、
//! 设置插件（shell、dialog、fs）。

pub mod commands;
pub mod events;
pub mod state;
