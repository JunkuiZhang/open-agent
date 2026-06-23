//! LLM HTTP 客户端。
//!
//! 封装 reqwest，与 DeepSeek API（OpenAI 兼容格式）通信。
//! 支持非流式 chat completion 和 SSE 流式 chat completion。

use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Client as HttpClient;
use secrecy::{ExposeSecret, SecretString};
use tracing::{debug, warn};

use super::types::{ChatMessage, LlmRequest, LlmResponse, StreamChunk, ToolDef};
use crate::error::LlmError;

/// 聊天补全 API 路径
const CHAT_COMPLETIONS_PATH: &str = "/chat/completions";

/// 默认请求超时（秒）
const DEFAULT_TIMEOUT_SECS: u64 = 120;

/// 默认最大重试次数
const DEFAULT_MAX_RETRIES: u32 = 3;

/// LLM 客户端，封装与 DeepSeek API 的 HTTP 通信
#[derive(Debug, Clone)]
pub struct LlmClient {
    /// API 基础 URL（如 https://api.deepseek.com/v1）
    base_url: String,
    /// API 密钥
    api_key: SecretString,
    /// 默认模型
    model: String,
    /// HTTP 客户端
    http_client: HttpClient,
    /// 最大重试次数
    max_retries: u32,
}

impl LlmClient {
    /// 创建新的 LLM 客户端
    pub fn new(
        api_key: SecretString,
        base_url: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        let http_client = HttpClient::builder()
            .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
            .build()
            .expect("创建 HTTP 客户端失败");

        Self {
            base_url: base_url.into(),
            api_key,
            model: model.into(),
            http_client,
            max_retries: DEFAULT_MAX_RETRIES,
        }
    }

    /// 设置最大重试次数
    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// 获取当前模型名
    pub fn model(&self) -> &str {
        &self.model
    }

    /// 获取 API 基础 URL
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// 发送非流式聊天补全请求
    ///
    /// # 参数
    /// - `messages`: 对话消息列表
    /// - `tools`: 可选的工具定义列表
    /// - `max_tokens`: 最大生成 token 数
    /// - `temperature`: 温度参数（0-2）
    pub async fn chat(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolDef]>,
        max_tokens: Option<u32>,
        temperature: Option<f64>,
        reasoning_effort: Option<&crate::config::settings::ReasoningEffort>,
    ) -> Result<LlmResponse, LlmError> {
        self.chat_with_model(
            messages,
            tools,
            max_tokens,
            temperature,
            reasoning_effort,
            None,
        )
        .await
    }

    /// 带模型覆盖的聊天补全（用于回退模型）
    pub async fn chat_with_model(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolDef]>,
        max_tokens: Option<u32>,
        temperature: Option<f64>,
        reasoning_effort: Option<&crate::config::settings::ReasoningEffort>,
        model_override: Option<&str>,
    ) -> Result<LlmResponse, LlmError> {
        let request = LlmRequest {
            model: model_override.unwrap_or(&self.model).to_string(),
            messages,
            tools,
            max_tokens,
            temperature,
            stream: Some(false),
            reasoning_effort: reasoning_effort.cloned(),
        };

        let url = format!("{}{CHAT_COMPLETIONS_PATH}", self.base_url);
        debug!("发送非流式请求到 {url}，{} 条消息", request.messages.len());

        let mut last_error = None;

        for attempt in 0..=self.max_retries {
            if attempt > 0 {
                let delay = 2u64.pow(attempt) as f64;
                debug!("第 {attempt} 次重试，等待 {delay}s");
                tokio::time::sleep(Duration::from_secs_f64(delay)).await;
            }

            match self.send_request(&url, &request).await {
                Ok(response) => return Ok(response),
                Err(LlmError::RateLimited { retry_after }) => {
                    warn!("被限流，等待 {retry_after}s 后重试");
                    tokio::time::sleep(Duration::from_secs(retry_after)).await;
                    last_error = Some(LlmError::RateLimited { retry_after });
                }
                Err(e) => {
                    warn!("请求失败（尝试 {attempt}/{}）：{e}", self.max_retries);
                    let retryable = e.is_retryable();
                    last_error = Some(e);
                    if !retryable {
                        break;
                    }
                }
            }
        }

        Err(last_error.unwrap_or(LlmError::Stream("超过最大重试次数".into())))
    }

    /// 发送单次请求
    async fn send_request(
        &self,
        url: &str,
        request: &LlmRequest<'_>,
    ) -> Result<LlmResponse, LlmError> {
        let response = self
            .http_client
            .post(url)
            .header(
                "Authorization",
                format!("Bearer {}", self.api_key.expose_secret()),
            )
            .header("Content-Type", "application/json")
            .json(request)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    LlmError::Network("请求超时".into())
                } else if e.is_connect() {
                    LlmError::Network(format!("连接失败：{e}"))
                } else {
                    LlmError::Http(e.to_string())
                }
            })?;

        let status = response.status();

        // 处理限流
        if status.as_u16() == 429 {
            let retry_after = response
                .headers()
                .get("Retry-After")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
                .unwrap_or(5);
            return Err(LlmError::RateLimited { retry_after });
        }

        // 处理其他 HTTP 错误
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(classify_api_error(status.as_u16(), body));
        }

        // 解析成功响应
        let llm_response: LlmResponse = response
            .json()
            .await
            .map_err(|e| LlmError::ResponseFormat(format!("响应解析失败：{e}")))?;

        Ok(llm_response)
    }

    /// 发送流式聊天补全请求（带重试）
    ///
    /// 返回 SSE 流，每个元素为一个增量块。
    /// 调用者需要自行拼接 token 和工具调用。
    ///
    /// # 参数
    /// - `messages`: 对话消息列表
    /// - `tools`: 可选的工具定义列表
    /// - `max_tokens`: 最大生成 token 数
    /// - `temperature`: 温度参数（0-2）
    pub async fn chat_stream(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolDef]>,
        max_tokens: Option<u32>,
        temperature: Option<f64>,
        reasoning_effort: Option<&crate::config::settings::ReasoningEffort>,
    ) -> Result<impl futures_util::Stream<Item = Result<StreamChunk, LlmError>> + use<>, LlmError>
    {
        self.chat_stream_with_model(
            messages,
            tools,
            max_tokens,
            temperature,
            reasoning_effort,
            None,
        )
        .await
    }

    /// 带模型覆盖的流式聊天补全（用于回退模型）
    pub async fn chat_stream_with_model(
        &self,
        messages: &[ChatMessage],
        tools: Option<&[ToolDef]>,
        max_tokens: Option<u32>,
        temperature: Option<f64>,
        reasoning_effort: Option<&crate::config::settings::ReasoningEffort>,
        model_override: Option<&str>,
    ) -> Result<impl futures_util::Stream<Item = Result<StreamChunk, LlmError>> + use<>, LlmError>
    {
        let request = LlmRequest {
            model: model_override.unwrap_or(&self.model).to_string(),
            messages,
            tools,
            max_tokens,
            temperature,
            stream: Some(true),
            reasoning_effort: reasoning_effort.cloned(),
        };

        let url = format!("{}{CHAT_COMPLETIONS_PATH}", self.base_url);

        let mut last_error = None;

        for attempt in 0..=self.max_retries {
            if attempt > 0 {
                let delay = 2u64.pow(attempt) as f64;
                debug!("流式请求第 {attempt} 次重试，等待 {delay}s");
                tokio::time::sleep(Duration::from_secs_f64(delay)).await;
            }

            match self.try_stream(&url, &request).await {
                Ok(stream) => return Ok(stream),
                Err(LlmError::RateLimited { retry_after }) => {
                    warn!("流式请求被限流，等待 {retry_after}s 后重试");
                    tokio::time::sleep(Duration::from_secs(retry_after)).await;
                    last_error = Some(LlmError::RateLimited { retry_after });
                }
                Err(e) => {
                    warn!("流式请求失败（尝试 {attempt}/{}）：{e}", self.max_retries);
                    let retryable = e.is_retryable();
                    last_error = Some(e);
                    if !retryable {
                        break;
                    }
                }
            }
        }

        Err(last_error.unwrap_or(LlmError::Stream("流式请求超过最大重试次数".into())))
    }

    /// 发送单次流式请求并返回 SSE 流
    async fn try_stream(
        &self,
        url: &str,
        request: &LlmRequest<'_>,
    ) -> Result<impl futures_util::Stream<Item = Result<StreamChunk, LlmError>> + use<>, LlmError>
    {
        let response = self
            .http_client
            .post(url)
            .header(
                "Authorization",
                format!("Bearer {}", self.api_key.expose_secret()),
            )
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream")
            .json(request)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    LlmError::Network("流式请求超时".into())
                } else if e.is_connect() {
                    LlmError::Network(format!("流式连接失败：{e}"))
                } else {
                    LlmError::Http(e.to_string())
                }
            })?;

        let status = response.status();

        if status.as_u16() == 429 {
            let retry_after = response
                .headers()
                .get("Retry-After")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
                .unwrap_or(5);
            return Err(LlmError::RateLimited { retry_after });
        }

        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(classify_api_error(status.as_u16(), body));
        }

        // 将 SSE 字节流转换为解析后的 StreamChunk 流
        let stream = {
            let mut buffer = String::new();

            response
                .bytes_stream()
                .map(move |result| match result {
                    Ok(bytes) => match String::from_utf8(bytes.to_vec()) {
                        Ok(text) => {
                            buffer.push_str(&text);
                            let (chunks, leftover) = parse_sse_with_buffer(&buffer);
                            buffer = leftover;
                            Ok(chunks)
                        }
                        Err(e) => Err(LlmError::Stream(format!("无效 UTF-8：{e}"))),
                    },
                    Err(e) => Err(LlmError::Stream(format!("流读取错误：{e}"))),
                })
                .flat_map(|result| match result {
                    Ok(chunks) => {
                        futures_util::stream::iter(chunks.into_iter().map(Ok).collect::<Vec<_>>())
                    }
                    Err(e) => futures_util::stream::iter(vec![Err(e)]),
                })
        };

        Ok(stream)
    }
}

/// 从累积缓冲区解析 SSE 帧，返回 (已解析的chunks, 未完成的后缀)
///
/// SSE 格式：`data: {...}\n\n`
/// 跨 TCP 分段的帧会被保留在缓冲区中等待下一个 chunk 补全。
/// 单行 JSON 解析失败仅 warn 并跳过，不终止整个流。
pub(crate) fn parse_sse_with_buffer(buffer: &str) -> (Vec<StreamChunk>, String) {
    let mut chunks = Vec::new();
    // 找到最后一个完整的 SSE 帧边界（\n\n）
    let last_complete = buffer.rfind("\n\n").map(|p| p + 2).unwrap_or(0);

    let complete = &buffer[..last_complete];
    let leftover = buffer[last_complete..].to_string();

    for line in complete.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(data) = line.strip_prefix("data: ") {
            if data == "[DONE]" {
                continue;
            }
            match serde_json::from_str::<StreamChunk>(data) {
                Ok(chunk) => chunks.push(chunk),
                Err(e) => {
                    // 单行损坏不终止流，仅跳过
                    warn!("SSE 行解析失败，跳过：{e}");
                }
            }
        }
    }

    (chunks, leftover)
}

fn classify_api_error(status: u16, body: String) -> LlmError {
    let normalized = body.to_lowercase();

    if matches!(status, 401 | 403)
        || contains_any(
            &normalized,
            &[
                "invalid api key",
                "unauthorized",
                "forbidden",
                "authentication",
            ],
        )
    {
        return LlmError::Authentication(body);
    }

    if contains_any(
        &normalized,
        &[
            "insufficient balance",
            "insufficient_quota",
            "quota",
            "billing",
            "balance",
        ],
    ) {
        return LlmError::QuotaExceeded(body);
    }

    if matches!(status, 400 | 413)
        && contains_any(
            &normalized,
            &[
                "context length",
                "context_length",
                "maximum context",
                "max context",
                "token limit",
                "too many tokens",
            ],
        )
    {
        return LlmError::ContextOverflow(body);
    }

    LlmError::Api { status, body }
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| text.contains(needle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::SecretString;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn classifies_authentication_errors() {
        let err = classify_api_error(401, r#"{"error":{"message":"Invalid API key"}}"#.into());
        assert!(matches!(err, LlmError::Authentication(_)));
        assert!(!err.is_retryable());
    }

    #[test]
    fn classifies_quota_errors_from_body() {
        let err = classify_api_error(400, "Insufficient Balance".into());
        assert!(matches!(err, LlmError::QuotaExceeded(_)));
        assert!(!err.is_retryable());
    }

    #[test]
    fn classifies_context_overflow_errors() {
        let err = classify_api_error(
            400,
            "This model's maximum context length is 65536 tokens".into(),
        );
        assert!(matches!(err, LlmError::ContextOverflow(_)));
        assert!(!err.is_retryable());
    }

    #[test]
    fn keeps_server_errors_retryable_api_errors() {
        let err = classify_api_error(503, "upstream unavailable".into());
        assert!(matches!(err, LlmError::Api { status: 503, .. }));
        assert!(err.is_retryable());
    }

    #[test]
    fn parses_streaming_reasoning_and_tool_call_delta() {
        let frame = concat!(
            "data: {\"id\":\"1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"reasoning_content\":\"先检查\",\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\"}}]},\"finish_reason\":null}]}\n\n",
            "data: {\"id\":\"1\",\"object\":\"chat.completion.chunk\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"pwd\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
            "data: [DONE]\n\n",
        );

        let (chunks, leftover) = parse_sse_with_buffer(frame);

        assert!(leftover.is_empty());
        assert_eq!(chunks.len(), 2);
        assert_eq!(
            chunks[0].choices[0].delta.reasoning_content.as_deref(),
            Some("先检查")
        );
        let first_call = chunks[0].choices[0]
            .delta
            .tool_calls
            .as_ref()
            .expect("tool call delta")
            .first()
            .expect("first delta");
        assert_eq!(first_call.id.as_deref(), Some("call_1"));
        assert_eq!(
            first_call.function.as_ref().and_then(|f| f.name.as_deref()),
            Some("bash")
        );
        assert_eq!(
            chunks[1].choices[0].delta.tool_calls.as_ref().unwrap()[0]
                .function
                .as_ref()
                .and_then(|f| f.arguments.as_deref()),
            Some("\"pwd\"}")
        );
    }

    #[test]
    fn keeps_incomplete_sse_frame_as_leftover() {
        let (chunks, leftover) = parse_sse_with_buffer(
            "data: {\"id\":\"1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hi\"}}]}\n\n\
             data: {\"id\":\"2\"",
        );

        assert_eq!(chunks.len(), 1);
        assert!(leftover.starts_with("data: {\"id\":\"2\""));
    }

    #[tokio::test]
    #[ignore = "requires loopback TCP listener; run with `cargo test -p oa-core mock_deepseek -- --ignored`"]
    async fn mock_deepseek_server_exercises_real_chat_request() {
        let response_body = r#"{
            "id": "mock-1",
            "object": "chat.completion",
            "created": 1710000000,
            "model": "deepseek-chat",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "mock ok"
                },
                "finish_reason": "stop"
            }],
            "usage": {
                "prompt_tokens": 4,
                "completion_tokens": 2,
                "total_tokens": 6
            }
        }"#;
        let server = spawn_mock_deepseek_server(response_body).await;
        let client = LlmClient::new(
            SecretString::from("sk-test".to_string()),
            server.base_url.clone(),
            "deepseek-chat",
        )
        .with_max_retries(0);

        let response = client
            .chat(
                &[ChatMessage::user("ping")],
                None,
                Some(32),
                Some(0.1),
                None,
            )
            .await
            .expect("mock response");

        assert_eq!(response.choices[0].message.content.as_deref(), Some("mock ok"));
        assert_eq!(response.usage.unwrap().total_tokens, 6);
        let request = server.request.await.expect("mock request");
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(request.contains("authorization: Bearer sk-test"));
        assert!(request.contains("\"model\":\"deepseek-chat\""));
        assert!(request.contains("\"stream\":false"));
    }

    struct MockDeepSeekServer {
        base_url: String,
        request: tokio::sync::oneshot::Receiver<String>,
    }

    async fn spawn_mock_deepseek_server(response_body: &'static str) -> MockDeepSeekServer {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock");
        let addr = listener.local_addr().expect("mock addr");
        let (tx, rx) = tokio::sync::oneshot::channel();

        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept mock");
            let mut buf = vec![0; 8192];
            let n = socket.read(&mut buf).await.expect("read request");
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            let _ = tx.send(request);

            let response = format!(
                "HTTP/1.1 200 OK\r\n\
                 content-type: application/json\r\n\
                 content-length: {}\r\n\
                 connection: close\r\n\
                 \r\n\
                 {}",
                response_body.len(),
                response_body
            );
            socket
                .write_all(response.as_bytes())
                .await
                .expect("write response");
        });

        MockDeepSeekServer {
            base_url: format!("http://{addr}/v1"),
            request: rx,
        }
    }
}
