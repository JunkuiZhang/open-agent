//! 统一错误类型定义。
//!
//! 使用 thiserror 派生宏定义所有可能的错误变体。

/// Agent 引擎可能产生的所有错误
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    /// LLM API 错误
    #[error("LLM API 错误：{0}")]
    Llm(#[from] LlmError),

    /// 工具执行错误
    #[error("工具执行错误：{0}")]
    Tool(String),

    /// 配置错误
    #[error("配置错误：{0}")]
    Config(#[from] ConfigError),

    /// I/O 错误
    #[error("I/O 错误：{0}")]
    Io(#[from] std::io::Error),

    /// 序列化错误
    #[error("序列化错误：{0}")]
    Serde(#[from] serde_json::Error),

    /// 上下文窗口超限
    #[error("上下文窗口超限：当前 {current} > 最大 {max} tokens")]
    ContextWindowExceeded { current: u32, max: u32 },

    /// 用户取消
    #[error("生成已被用户取消")]
    Cancelled,

    /// 其他错误
    #[error("{0}")]
    Other(#[from] anyhow::Error),
}

/// LLM 客户端错误
#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    /// HTTP 请求错误
    #[error("HTTP 错误：{0}")]
    Http(String),

    /// API 返回错误
    #[error("API 返回错误：{status} - {body}")]
    Api { status: u16, body: String },

    /// 限流错误
    #[error("被限流，请在 {retry_after}s 后重试")]
    RateLimited { retry_after: u64 },

    /// 流错误
    #[error("流错误：{0}")]
    Stream(String),
}

/// 配置错误
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// 配置文件读取错误
    #[error("配置文件读取失败：{0}")]
    Read(String),

    /// 配置文件解析错误
    #[error("配置文件解析失败：{0}")]
    Parse(String),

    /// 配置文件写入错误
    #[error("配置文件写入失败：{0}")]
    Write(String),

    /// 缺少 API Key
    #[error("API Key 未设置，请在配置中设置或设置环境变量 OPEN_AGENT_API_KEY")]
    MissingApiKey,
}
