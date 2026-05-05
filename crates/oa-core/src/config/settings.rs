//! 应用配置结构体。
//!
//! 定义 AppConfig 及其子结构体，全部支持 TOML/JSON 序列化和默认值。

use secrecy::SecretString;
use serde::{Deserialize, Serialize};

/// 应用完整配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// LLM 相关配置
    pub llm: LlmConfig,
    /// 上下文窗口配置
    pub context: ContextConfig,
    /// Agent 运行配置
    pub agent: AgentConfig,
    /// 功能开关
    pub features: FeatureFlags,
}

/// LLM 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    /// DeepSeek API 密钥（序列化时不脱敏，运行时注意不要打印此字段）
    pub api_key: String,
    /// 模型标识符
    pub model: String,
    /// API 基础 URL
    pub base_url: String,
    /// 每轮最大生成 token 数
    pub max_tokens: u32,
    /// 温度参数（0.0 - 2.0）
    pub temperature: f64,
}

/// 上下文窗口配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    /// 触发压缩的 token 阈值（总窗口大小）
    pub window_size: usize,
    /// 压缩策略
    pub compaction_strategy: CompactionStrategy,
    /// 压缩时保留的最近消息数
    pub keep_recent_messages: usize,
}

/// 上下文压缩策略
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompactionStrategy {
    /// 丢弃旧消息并插入提示（当前未调用 LLM 生成真实摘要）
    TruncateWithNotice,
    /// 直接丢弃最旧的消息（保留系统提示词和工具结果）
    DropOldest,
}

/// Agent 运行配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    /// 系统提示词
    pub system_prompt: String,
    /// 每条用户消息最大工具调用轮数
    pub max_tool_rounds: u32,
    /// 工具默认执行超时（毫秒）
    pub tool_timeout_ms: u64,
}

/// 功能开关
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureFlags {
    /// MCP 协议支持
    pub mcp_support: bool,
    /// 多模型/多提供商切换
    pub multi_model: bool,
    /// Token 流式输出
    pub streaming: bool,
    /// UI 中展示工具调用详情
    pub tool_visualization: bool,
    /// 自动注入项目上下文
    pub workspace_aware: bool,
}

// ── 默认值 ──

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            llm: LlmConfig::default(),
            context: ContextConfig::default(),
            agent: AgentConfig::default(),
            features: FeatureFlags::default(),
        }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            model: "deepseek-chat".into(),
            base_url: "https://api.deepseek.com/v1".into(),
            max_tokens: 4096,
            temperature: 0.7,
        }
    }
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            window_size: 64_000,
            compaction_strategy: CompactionStrategy::TruncateWithNotice,
            keep_recent_messages: 20,
        }
    }
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            system_prompt: String::new(),
            max_tool_rounds: 25,
            tool_timeout_ms: 30_000,
        }
    }
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            mcp_support: false,
            multi_model: false,
            streaming: true,
            tool_visualization: true,
            workspace_aware: true,
        }
    }
}

// ── 辅助方法 ──

impl LlmConfig {
    /// 检查 API Key 是否已设置
    pub fn has_api_key(&self) -> bool {
        !self.api_key.is_empty()
    }

    /// 获取 API Key 作为 SecretString（安全类型，不会在日志中泄露）
    pub fn api_key_secret(&self) -> SecretString {
        SecretString::from(self.api_key.clone())
    }
}

impl AppConfig {
    /// 从环境变量覆盖 API Key
    pub fn apply_env_overrides(&mut self) {
        if let Ok(key) = std::env::var("OPEN_AGENT_API_KEY") {
            if !key.is_empty() {
                self.llm.api_key = key;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.llm.model, "deepseek-chat");
        assert_eq!(cfg.llm.max_tokens, 4096);
        assert_eq!(cfg.context.window_size, 64_000);
        assert_eq!(cfg.agent.max_tool_rounds, 25);
        assert!(cfg.features.streaming);
        assert!(!cfg.features.mcp_support);
    }

    #[test]
    fn test_serialize_deserialize() {
        let cfg = AppConfig::default();
        let toml_str = toml::to_string_pretty(&cfg).expect("序列化失败");
        let restored: AppConfig = toml::from_str(&toml_str).expect("反序列化失败");
        assert_eq!(restored.llm.model, cfg.llm.model);
    }

    #[test]
    fn test_env_override() {
        let mut cfg = AppConfig::default();
        unsafe { std::env::set_var("OPEN_AGENT_API_KEY", "sk-env-test") };
        cfg.apply_env_overrides();
        assert_eq!(cfg.llm.api_key, "sk-env-test");
        unsafe { std::env::remove_var("OPEN_AGENT_API_KEY") };
    }

    #[test]
    fn test_api_key_secret() {
        let mut cfg = LlmConfig::default();
        cfg.api_key = "sk-secret".into();
        let secret = cfg.api_key_secret();
        // expose_secret 需要导入 secrecy::ExposeSecret
        use secrecy::ExposeSecret;
        assert_eq!(secret.expose_secret(), "sk-secret");
    }
}
