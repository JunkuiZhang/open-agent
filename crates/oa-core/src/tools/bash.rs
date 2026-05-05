//! Shell 命令执行工具。
//!
//! 通过 tokio::process::Command 执行 shell 命令。
//! 可配置超时、权限控制，返回 stdout、stderr 和退出码。
