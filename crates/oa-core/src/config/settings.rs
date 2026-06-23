//! 应用配置结构体。
//!
//! 定义 AppConfig 及其子结构体，全部支持 TOML/JSON 序列化和默认值。
//!
//! AppConfig 使用 #[serde(try_from = "AppConfigRaw")] 反序列化，
//! 旧格式（无 models/agents 字段）在反序列化时自动迁移，无需调用者处理。

use crate::hooks::HooksConfig;
use crate::llm::deepseek::DeepSeekModelCapabilities;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

/// 默认模型名
const DEFAULT_MODEL: &str = "deepseek-chat";
/// 默认 API 地址
const DEFAULT_BASE_URL: &str = "https://api.deepseek.com/v1";

/// 应用完整配置
///
/// 序列化直接使用 derive(Serialize)，反序列化走 AppConfigRaw → TryFrom，
/// 确保 models/agents 在构造后始终非空。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "AppConfigRaw")]
pub struct AppConfig {
    pub llm: LlmConfig,
    pub context: ContextConfig,
    pub agent: AgentConfig,
    pub features: FeatureFlags,
    pub models: Vec<ModelProfile>,
    pub agents: Vec<AgentProfile>,
    /// Hooks 配置
    #[serde(default)]
    pub hooks: HooksConfig,
}

/// 反序列化中间结构体（字段可选，用于兼容旧格式）
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct AppConfigRaw {
    llm: LlmConfig,
    context: ContextConfig,
    agent: AgentConfig,
    features: FeatureFlags,
    #[serde(default)]
    models: Vec<ModelProfile>,
    #[serde(default)]
    agents: Vec<AgentProfile>,
    #[serde(default)]
    hooks: HooksConfig,
}

impl TryFrom<AppConfigRaw> for AppConfig {
    type Error = String;

    fn try_from(raw: AppConfigRaw) -> Result<Self, Self::Error> {
        let models = if raw.models.is_empty() {
            let url = raw.llm.base_url.trim_end_matches('/');
            let base_url = if url.ends_with("/v1") {
                url.to_string()
            } else {
                format!("{url}/v1")
            };
            vec![ModelProfile {
                id: "default".into(),
                name: raw.llm.model.clone(),
                api_key: raw.llm.api_key.clone(),
                base_url,
                model: raw.llm.model.clone(),
                max_tokens: raw.llm.max_tokens,
                temperature: raw.llm.temperature,
                context_window: raw.context.window_size,
                reasoning_effort: None,
            }]
        } else {
            raw.models
        };

        let agents = if raw.agents.is_empty() {
            let prompt = if raw.agent.system_prompt.is_empty() {
                AgentProfile::default_agent().system_prompt
            } else {
                raw.agent.system_prompt.clone()
            };
            vec![AgentProfile {
                id: "coder".into(),
                name: "编程助手".into(),
                model_id: "default".into(),
                system_prompt: prompt,
                max_tool_rounds: raw.agent.max_tool_rounds,
                tool_timeout_ms: raw.agent.tool_timeout_ms,
                permission_mode: PermissionMode::Auto,
            }]
        } else {
            raw.agents
        };

        Ok(Self {
            llm: raw.llm,
            context: raw.context,
            agent: raw.agent,
            features: raw.features,
            models,
            agents,
            hooks: raw.hooks,
        })
    }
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
    /// 模型标识符（如 DEFAULT_MODEL）
    pub model: String,
    /// 每轮最大生成 token 数
    pub max_tokens: u32,
    /// 温度参数（0.0 - 2.0）
    pub temperature: f64,
    /// 上下文窗口大小（不同模型差异大，deepseek-chat=64k, deepseek-v4=1M）
    pub context_window: usize,
    /// DeepSeek 推理深度（high / max），None 表示不传此参数
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
}

/// DeepSeek 推理深度
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningEffort {
    High,
    Max,
}

/// 工具权限模式
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionMode {
    /// 所有工具自动执行
    Auto,
    /// 只读工具自动通过，写入/执行需用户确认
    Edit,
    /// 计划模式：只能读取文件和写入计划文件，不可执行命令
    Plan,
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
    /// 权限模式
    pub permission_mode: PermissionMode,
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
    pub permission_mode: PermissionMode,
    pub max_tokens: u32,
    pub temperature: f64,
    /// DeepSeek 推理深度（high / max）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Skill name → body 映射（运行时注入，非持久化）
    #[serde(skip)]
    pub skills: std::collections::HashMap<String, String>,
    /// 进入 Plan 之前的权限模式，ExitPlanMode 时恢复
    #[serde(skip, default)]
    pub pre_plan_mode: Option<PermissionMode>,
    /// 主模型失败时使用的回退模型（model id），None 表示不启用回退
    #[serde(default)]
    pub fallback_model: Option<String>,
    // TODO(#7): 模型特定 prompt 覆盖 — HashMap<model_id, extra_instructions>
    // 借鉴 cc-haha 的 per-model prompt overrides，在 build_system_prompt 时
    // 根据 model_name 匹配注入额外的指令段。需要：
    // 1. AgentConfig 添加 prompt_overrides: HashMap<String, String>
    // 2. build_system_prompt() 接受 model_name 参数并应用覆盖
    // 3. 前端 SettingsPanel 添加 Prompt Overrides 编辑区域
    // pub prompt_overrides: HashMap<String, String>,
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
            hooks: HooksConfig::default(),
        }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        let caps = DeepSeekModelCapabilities::for_model(DEFAULT_MODEL);
        Self {
            api_key: String::new(),
            model: DEFAULT_MODEL.into(),
            base_url: DEFAULT_BASE_URL.into(),
            max_tokens: caps.default_max_tokens,
            temperature: 0.7,
        }
    }
}

impl Default for ContextConfig {
    fn default() -> Self {
        let caps = DeepSeekModelCapabilities::for_model(DEFAULT_MODEL);
        Self {
            window_size: caps.context_window,
            compaction_strategy: CompactionStrategy::TruncateWithNotice,
            keep_recent_messages: 20,
        }
    }
}

impl Default for AgentConfig {
    fn default() -> Self {
        let caps = DeepSeekModelCapabilities::for_model(DEFAULT_MODEL);
        Self {
            system_prompt: String::new(),
            max_tool_rounds: 25,
            tool_timeout_ms: 30_000,
            permission_mode: PermissionMode::Auto,
            max_tokens: caps.default_max_tokens,
            temperature: 0.7,
            reasoning_effort: None,
            skills: std::collections::HashMap::new(),
            fallback_model: None,
            pre_plan_mode: None,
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
        let caps = DeepSeekModelCapabilities::for_model(DEFAULT_MODEL);
        Self {
            id: "default".into(),
            name: "DeepSeek Chat".into(),
            api_key: String::new(),
            base_url: DEFAULT_BASE_URL.into(),
            model: DEFAULT_MODEL.into(),
            max_tokens: caps.default_max_tokens,
            temperature: 0.7,
            context_window: caps.context_window,
            reasoning_effort: None,
        }
    }
}

impl AgentProfile {
    fn default_agent() -> Self {
        Self {
            id: "coder".into(),
            name: "编程助手".into(),
            model_id: "default".into(),
            system_prompt: include_str!("../prompts/system.md").to_string(),
            max_tool_rounds: 25,
            tool_timeout_ms: 30_000,
            permission_mode: PermissionMode::Edit,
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
        let caps = DeepSeekModelCapabilities::for_model(DEFAULT_MODEL);
        assert_eq!(cfg.models.len(), 1);
        assert_eq!(cfg.models[0].model, DEFAULT_MODEL);
        assert_eq!(cfg.models[0].context_window, caps.context_window);
        assert_eq!(cfg.models[0].max_tokens, caps.default_max_tokens);
        assert_eq!(cfg.context.window_size, caps.context_window);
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
        assert_eq!(restored.active_model().model, DEFAULT_MODEL);
    }

    #[test]
    fn test_plan_permission_mode_round_trip() {
        let mut cfg = AppConfig::default();
        cfg.agent.permission_mode = PermissionMode::Plan;
        cfg.agents[0].permission_mode = PermissionMode::Plan;

        let toml_str = toml::to_string_pretty(&cfg).expect("序列化失败");
        let restored: AppConfig = toml::from_str(&toml_str).expect("反序列化失败");

        assert_eq!(restored.agent.permission_mode, PermissionMode::Plan);
        assert_eq!(restored.agents[0].permission_mode, PermissionMode::Plan);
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
