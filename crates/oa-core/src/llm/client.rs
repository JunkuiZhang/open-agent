//! LLM HTTP 客户端。
//!
//! 封装 reqwest，支持：
//! - `chat()` — 非流式聊天补全
//! - `chat_stream()` — SSE 流式聊天补全
//! - 认证（Bearer Token）、超时、重试和错误转换
