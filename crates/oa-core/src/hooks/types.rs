//! Hooks 系统类型定义。

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── Hook 配置 ──

/// 单个 Hook 定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookDefinition {
    /// 匹配规则：对 tool_name 做字符串包含匹配，不填 = 匹配所有
    #[serde(default)]
    pub matcher: Option<String>,
    /// Hook 类型
    #[serde(rename = "type")]
    pub hook_type: HookType,
    /// 超时（毫秒），默认 5000
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
    /// command 类型：shell 命令
    #[serde(default)]
    pub command: Option<String>,
    /// prompt 类型：给 LLM 的 prompt
    #[serde(default)]
    pub prompt: Option<String>,
}

fn default_timeout() -> u64 {
    5000
}

/// Hook 类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookType {
    Command,
    Prompt,
}

/// Hook 配置（挂载在 AppConfig.hooks）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HooksConfig {
    #[serde(rename = "PreToolUse", default)]
    pub pre_tool_use: Vec<HookDefinition>,
    #[serde(rename = "PostToolUse", default)]
    pub post_tool_use: Vec<HookDefinition>,
    #[serde(rename = "UserPromptSubmit", default)]
    pub user_prompt_submit: Vec<HookDefinition>,
    #[serde(rename = "SessionStart", default)]
    pub session_start: Vec<HookDefinition>,
    #[serde(rename = "Notification", default)]
    pub notification: Vec<HookDefinition>,
}

impl HooksConfig {
    /// 构建事件 → hook 列表的分发映射
    pub(crate) fn to_map(&self) -> HashMap<HookEvent, Vec<HookDefinition>> {
        let mut map = HashMap::new();
        if !self.pre_tool_use.is_empty() {
            map.insert(HookEvent::PreToolUse, self.pre_tool_use.clone());
        }
        if !self.post_tool_use.is_empty() {
            map.insert(HookEvent::PostToolUse, self.post_tool_use.clone());
        }
        if !self.user_prompt_submit.is_empty() {
            map.insert(HookEvent::UserPromptSubmit, self.user_prompt_submit.clone());
        }
        if !self.session_start.is_empty() {
            map.insert(HookEvent::SessionStart, self.session_start.clone());
        }
        if !self.notification.is_empty() {
            map.insert(HookEvent::Notification, self.notification.clone());
        }
        map
    }

    /// 合并另一个 HooksConfig（other 的 hook 追加到对应事件末尾）
    pub fn merge(&mut self, other: &HooksConfig) {
        self.pre_tool_use.extend(other.pre_tool_use.clone());
        self.post_tool_use.extend(other.post_tool_use.clone());
        self.user_prompt_submit
            .extend(other.user_prompt_submit.clone());
        self.session_start.extend(other.session_start.clone());
        self.notification.extend(other.notification.clone());
    }
}

/// 加载项目级 hooks 配置（{workspace}/.open-agent/hooks.json）
pub fn load_project_hooks(workspace: &std::path::Path) -> Option<HooksConfig> {
    let path = workspace.join(".open-agent").join("hooks.json");
    let content = std::fs::read_to_string(&path).ok()?;
    match serde_json::from_str::<HooksConfig>(&content) {
        Ok(config) => Some(config),
        Err(e) => {
            tracing::warn!("解析项目 hooks 配置失败 {}：{e}", path.display());
            None
        }
    }
}

// ── 事件枚举 ──

/// Hook 事件（引擎生命周期中的触发点）
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HookEvent {
    /// 模型要调用工具（可拦截/修改参数）
    PreToolUse,
    /// 工具执行完成后
    PostToolUse,
    /// 用户发送消息
    UserPromptSubmit,
    /// 会话开始
    SessionStart,
    /// 需要通知用户
    Notification,
}

impl HookEvent {
    pub fn as_str(&self) -> &'static str {
        match self {
            HookEvent::PreToolUse => "PreToolUse",
            HookEvent::PostToolUse => "PostToolUse",
            HookEvent::UserPromptSubmit => "UserPromptSubmit",
            HookEvent::SessionStart => "SessionStart",
            HookEvent::Notification => "Notification",
        }
    }
}

// ── 执行上下文 ──

/// Hook 执行上下文（传递给 hook 的环境变量和元数据）
#[derive(Debug, Clone)]
pub struct HookContext {
    /// 触发事件
    pub event: HookEvent,
    /// 工具名（PreToolUse / PostToolUse 时）
    pub tool_name: Option<String>,
    /// 工具参数 JSON（PreToolUse / PostToolUse 时）
    pub tool_args: Option<serde_json::Value>,
    /// 工具结果（PostToolUse 时）
    pub tool_result: Option<String>,
    /// 工具是否出错（PostToolUse 时）
    pub tool_is_error: bool,
    /// 用户输入（UserPromptSubmit 时）
    pub user_message: Option<String>,
    /// 工作空间路径
    pub workspace_root: Option<PathBuf>,
}

impl HookContext {
    /// PreToolUse / PostToolUse 用
    pub fn for_tool(
        event: HookEvent,
        tool_name: &str,
        tool_args: &Value,
        tool_result: Option<&str>,
        tool_is_error: bool,
        workspace_root: Option<&PathBuf>,
    ) -> Self {
        Self {
            event,
            tool_name: Some(tool_name.into()),
            tool_args: Some(tool_args.clone()),
            tool_result: tool_result.map(String::from),
            tool_is_error,
            user_message: None,
            workspace_root: workspace_root.cloned(),
        }
    }

    /// UserPromptSubmit / SessionStart / Notification 用
    pub fn for_message(
        event: HookEvent,
        user_message: Option<&str>,
        workspace_root: Option<&PathBuf>,
    ) -> Self {
        Self {
            event,
            tool_name: None,
            tool_args: None,
            tool_result: None,
            tool_is_error: false,
            user_message: user_message.map(String::from),
            workspace_root: workspace_root.cloned(),
        }
    }

    /// 事件名称字符串
    pub fn event_name(&self) -> &str {
        self.event.as_str()
    }

    /// 工具参数 JSON 字符串
    pub fn tool_args_json(&self) -> String {
        self.tool_args
            .as_ref()
            .map(|v| v.to_string())
            .unwrap_or_default()
    }

    /// 工作空间路径字符串
    pub fn workspace_root_str(&self) -> String {
        self.workspace_root
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }
}

// ── 执行结果 ──

/// Hook 执行结果
#[derive(Debug, Clone)]
pub enum HookOutcome {
    /// 继续正常流程
    Continue,
    /// 阻断当前操作
    Block {
        reason: String,
    },
    /// 阻断并附加额外上下文（command hook 的 stdout 输出）
    Context {
        content: String,
    },
}
