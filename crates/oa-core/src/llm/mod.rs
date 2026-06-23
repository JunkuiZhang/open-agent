//! LLM 集成层。
//!
//! 封装与 DeepSeek API（OpenAI 兼容格式）的 HTTP 通信，
//! 包括非流式请求、SSE 流式请求和 Token 计数。

pub mod client;
pub mod deepseek;
pub mod token_counter;
pub mod types;
