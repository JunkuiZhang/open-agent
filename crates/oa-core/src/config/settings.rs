//! 应用配置结构体。
//!
//! 定义 AppConfig 及其子结构体，全部支持 TOML/JSON 序列化和默认值。

use secrecy::SecretString;
use serde::{Deserialize, Serialize};

/// 应用完整配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// LLM 配置（向后兼容：无 models 列表时作为默认模型）
    pub llm: LlmConfig,
    /// 上下文窗口配置
    pub context: ContextConfig,
    /// Agent 运行配置（向后兼容）
    pub agent: AgentConfig,
    /// 功能开关
    pub features: FeatureFlags,
    /// 已配置的模型列表（多模型支持）
    #[serde(default)]
    pub models: Vec<ModelProfile>,
    /// Agent 列表（多 Agent 支持）
    #[serde(default)]
    pub agents: Vec<AgentProfile>,
}

/// 模型配置（一个模型一个实例）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelProfile {
    /// 唯一标识符（如 "default", "deepseek-v4"）
    pub id: String,
    /// 显示名称
    pub name: String,
    /// API 密钥
    pub api_key: String,
    /// API 基础 URL
    pub base_url: String,
    /// 模型标识符（如 "deepseek-chat"）
    pub model: String,
    /// 每轮最大生成 token 数
    pub max_tokens: u32,
    /// 温度参数（0.0 - 2.0）
    pub temperature: f64,
}

/// Agent 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProfile {
    /// 唯一标识符
    pub id: String,
    /// 显示名称（如 "编程助手"）
    pub name: String,
    /// 使用的模型 ID（引用 ModelProfile::id）
    pub model_id: String,
    /// 系统提示词
    pub system_prompt: String,
    /// 每条用户消息最大工具调用轮数
    pub max_tool_rounds: u32,
    /// 工具默认执行超时（毫秒）
    pub tool_timeout_ms: u64,
}

/// LLM 配置（向后兼容旧配置格式）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub max_tokens: u32,
    pub temperature: f64,
}

/// 上下文窗口配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    pub window_size: usize,
    pub compaction_strategy: CompactionStrategy,
    pub keep_recent_messages: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompactionStrategy {
    TruncateWithNotice,
    DropOldest,
}

/// Agent 运行配置（向后兼容旧配置格式）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    pub system_prompt: String,
    pub max_tool_rounds: u32,
    pub tool_timeout_ms: u64,
}

/// 功能开关
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureFlags {
    pub mcp_support: bool,
    pub multi_model: bool,
    pub streaming: bool,
    pub tool_visualization: bool,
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
            models: vec![ModelProfile::default_model()],
            agents: vec![AgentProfile::default_agent()],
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

impl ModelProfile {
    fn default_model() -> Self {
        Self {
            id: "default".into(),
            name: "DeepSeek Chat".into(),
            api_key: String::new(),
            base_url: "https://api.deepseek.com/v1".into(),
            model: "deepseek-chat".into(),
            max_tokens: 4096,
            temperature: 0.7,
        }
    }
}

impl AgentProfile {
    fn default_agent() -> Self {
        Self {
            id: "coder".into(),
            name: "编程助手".into(),
            model_id: "default".into(),
            system_prompt: String::new(),
            max_tool_rounds: 25,
            tool_timeout_ms: 30_000,
        }
    }
}

// ── 辅助方法 ──

impl LlmConfig {
    pub fn has_api_key(&self) -> bool {
        !self.api_key.is_empty()
    }
    pub fn api_key_secret(&self) -> SecretString {
        SecretString::from(self.api_key.clone())
    }
}

impl AppConfig {
    /// 从环境变量覆盖默认模型的 API Key
    pub fn apply_env_overrides(&mut self) {
        if let Ok(key) = std::env::var("OPEN_AGENT_API_KEY") {
            if !key.is_empty() {
                self.llm.api_key = key.clone();
                for m in &mut self.models {
                    if m.api_key.is_empty() {
                        m.api_key = key.clone();
                    }
                }
            }
        }
    }

    /// 从旧格式迁移：如果 models/agents 为空，从 llm/agent 构建默认项
    pub fn normalize(&mut self) {
        if self.models.is_empty() {
            self.models.push(ModelProfile {
                id: "default".into(),
                name: self.llm.model.clone(),
                api_key: self.llm.api_key.clone(),
                base_url: self.llm.base_url.clone(),
                model: self.llm.model.clone(),
                max_tokens: self.llm.max_tokens,
                temperature: self.llm.temperature,
            });
        }
        if self.agents.is_empty() {
            self.agents.push(AgentProfile {
                id: "coder".into(),
                name: "编程助手".into(),
                model_id: "default".into(),
                system_prompt: self.agent.system_prompt.clone(),
                max_tool_rounds: self.agent.max_tool_rounds,
                tool_timeout_ms: self.agent.tool_timeout_ms,
            });
        }
    }

    /// 获取指定 ID 的模型配置
    pub fn find_model(&self, id: &str) -> Option<&ModelProfile> {
        self.models.iter().find(|m| m.id == id)
    }

    /// 获取当前活跃的模型
    pub fn active_model(&self) -> &ModelProfile {
        if let Some(agent) = self.agents.first() {
            if let Some(model) = self.find_model(&agent.model_id) {
                return model;
            }
        }
        self.models
            .first()
            .expect("models 不应为空（normalize() 保证至少有一个）")
    }

    /// 获取当前活跃的 Agent
    pub fn active_agent(&self) -> &AgentProfile {
        self.agents
            .first()
            .expect("agents 不应为空（normalize() 保证至少有一个）")
    }
}

impl ModelProfile {
    pub fn has_api_key(&self) -> bool {
        !self.api_key.is_empty()
    }
    pub fn api_key_secret(&self) -> SecretString {
        SecretString::from(self.api_key.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.models.len(), 1);
        assert_eq!(cfg.models[0].model, "deepseek-chat");
        assert_eq!(cfg.agents.len(), 1);
        assert_eq!(cfg.agents[0].name, "编程助手");
        assert_eq!(cfg.active_model().id, "default");
        assert_eq!(cfg.active_agent().id, "coder");
    }

    #[test]
    fn test_serialize_deserialize() {
        let cfg = AppConfig::default();
        let toml_str = toml::to_string_pretty(&cfg).expect("序列化失败");
        let restored: AppConfig = toml::from_str(&toml_str).expect("反序列化失败");
        assert_eq!(restored.models.len(), 1);
        assert_eq!(restored.active_model().model, "deepseek-chat");
    }

    #[test]
    fn test_env_override() {
        let mut cfg = AppConfig::default();
        unsafe { std::env::set_var("OPEN_AGENT_API_KEY", "sk-env-test") };
        cfg.apply_env_overrides();
        assert_eq!(cfg.llm.api_key, "sk-env-test");
        assert_eq!(cfg.models[0].api_key, "sk-env-test");
        unsafe { std::env::remove_var("OPEN_AGENT_API_KEY") };
    }
}
