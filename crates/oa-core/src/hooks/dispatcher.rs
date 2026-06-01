//! Hook 分发器 — 事件驱动的 hook 匹配和执行引擎。

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::llm::client::LlmClient;

use super::executors::{execute_command_hook, execute_prompt_hook};
use super::types::{HookContext, HookDefinition, HookEvent, HookOutcome, HookType};

/// Hook 配置（从 AppConfig.hooks 加载）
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
    /// 构建分发映射
    fn to_map(&self) -> HashMap<HookEvent, Vec<HookDefinition>> {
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
}

/// Hook 分发器
///
/// 管理已注册的 hooks，在事件发生时按序执行匹配的 hook。
/// 不可变（从配置一次性加载），通过 Arc 共享。
#[derive(Debug, Clone)]
pub struct HookDispatcher {
    hooks: HashMap<HookEvent, Vec<HookDefinition>>,
}

impl HookDispatcher {
    /// 创建空的分发器（hooks 未配置时）
    pub fn empty() -> Self {
        Self {
            hooks: HashMap::new(),
        }
    }

    /// 从 HooksConfig 构建分发器
    pub fn from_config(config: &HooksConfig) -> Self {
        Self {
            hooks: config.to_map(),
        }
    }

    /// 分发事件，执行所有匹配的 hooks（按注册顺序）
    ///
    /// `llm_client` 仅在 prompt 类型 hook 时需要。
    pub async fn dispatch(
        &self,
        event: HookEvent,
        ctx: &HookContext,
        llm_client: Option<&Arc<LlmClient>>,
    ) -> Vec<HookOutcome> {
        let hooks = match self.hooks.get(&event) {
            Some(h) => h,
            None => return Vec::new(),
        };

        let mut outcomes = Vec::with_capacity(hooks.len());
        for hook in hooks {
            if !matches_hook(hook, ctx) {
                continue;
            }

            info!("Hook 触发：{} → {}", event.as_str(), hook_type_str(&hook.hook_type));

            let outcome = match hook.hook_type {
                HookType::Command => execute_command_hook(hook, ctx).await,
                HookType::Prompt => {
                    if let Some(client) = llm_client {
                        execute_prompt_hook(hook, ctx, client).await
                    } else {
                        // 没有 LLM 客户端 → 跳过 prompt hook
                        HookOutcome::Continue
                    }
                }
            };

            // Block 立即返回，后续 hook 不再执行
            if matches!(outcome, HookOutcome::Block { .. }) {
                outcomes.push(outcome);
                return outcomes;
            }

            outcomes.push(outcome);
        }
        outcomes
    }
}

/// 检查 hook 的 matcher 是否匹配当前上下文
fn matches_hook(hook: &HookDefinition, ctx: &HookContext) -> bool {
    match &hook.matcher {
        None => true,
        Some(pattern) => {
            let target = match ctx.event {
                HookEvent::PreToolUse | HookEvent::PostToolUse => {
                    ctx.tool_name.as_deref().unwrap_or("")
                }
                _ => "",
            };
            target.contains(pattern.as_str())
        }
    }
}

fn hook_type_str(t: &HookType) -> &'static str {
    match t {
        HookType::Command => "command",
        HookType::Prompt => "prompt",
    }
}
