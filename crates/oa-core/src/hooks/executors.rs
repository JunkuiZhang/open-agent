//! Hook 执行器 — command 和 prompt 两种类型的实际执行逻辑。

use std::sync::Arc;
use std::time::Duration;

use tracing::warn;

use crate::llm::client::LlmClient;
use crate::llm::types::ChatMessage;

use super::types::{HookContext, HookDefinition, HookOutcome};

/// 执行 command 类型 hook
///
/// 启动 shell 子进程，注入环境变量，捕获 stdout/stderr。
/// - 成功 + stdout 非空 → Context（附加内容）
/// - 成功 + stdout 为空 → Continue
/// - 失败 → 仅 warn，返回 Continue（不阻断）
pub(super) async fn execute_command_hook(
    hook: &HookDefinition,
    ctx: &HookContext,
) -> HookOutcome {
    let cmd = match &hook.command {
        Some(c) => substitute_env_vars(c, ctx),
        None => return HookOutcome::Continue,
    };

    let timeout = Duration::from_millis(hook.timeout_ms);

    let result = tokio::time::timeout(timeout, async {
        let mut child = shell_command(&cmd, ctx);
        child.output().await
    })
    .await;

    match result {
        Ok(Ok(out)) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if stdout.is_empty() {
                HookOutcome::Continue
            } else {
                HookOutcome::Context { content: stdout }
            }
        }
        Ok(Ok(out)) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            warn!(
                "Hook command 执行失败（exit {}）：{}",
                out.status,
                stderr.trim()
            );
            HookOutcome::Continue
        }
        Ok(Err(e)) => {
            warn!("Hook command 启动失败：{e}");
            HookOutcome::Continue
        }
        Err(_) => {
            warn!("Hook command 超时（{}ms）", hook.timeout_ms);
            HookOutcome::Continue
        }
    }
}

/// 执行 prompt 类型 hook
///
/// 调 LLM 处理 hook prompt，根据返回内容决定是否阻断。
/// - LLM 返回含 "block" → Block
/// - LLM 调用失败/超时 → Continue
pub(super) async fn execute_prompt_hook(
    hook: &HookDefinition,
    ctx: &HookContext,
    llm_client: &Arc<LlmClient>,
) -> HookOutcome {
    let prompt = match &hook.prompt {
        Some(p) => substitute_env_vars(p, ctx),
        None => return HookOutcome::Continue,
    };

    let messages = vec![
        ChatMessage::system(
            "你是 Hook 执行器。分析 hook 上下文并做出判断。\
             如果要阻断操作，回复中包含 BLOCK 和原因。如果允许，回复 ALLOW。\
             只回复一个词加简短理由（不超过 50 字）。",
        ),
        ChatMessage::user(&prompt),
    ];

    let timeout = Duration::from_millis(hook.timeout_ms);
    let result = tokio::time::timeout(
        timeout,
        llm_client.chat(&messages, None, Some(256), Some(0.1), None),
    )
    .await;

    match result {
        Ok(Ok(response)) => {
            let text = response
                .choices
                .first()
                .and_then(|c| c.message.content.as_deref())
                .unwrap_or("");
            if text.to_uppercase().contains("BLOCK") {
                HookOutcome::Block {
                    reason: text.to_string(),
                }
            } else {
                HookOutcome::Continue
            }
        }
        Ok(Err(e)) => {
            warn!("Prompt hook LLM 调用失败：{e}");
            HookOutcome::Continue
        }
        Err(_) => {
            warn!("Prompt hook 超时（{}ms）", hook.timeout_ms);
            HookOutcome::Continue
        }
    }
}

// ── 内部辅助 ──

/// 替换 prompt/command 中的环境变量占位符
fn substitute_env_vars(template: &str, ctx: &HookContext) -> String {
    template
        .replace("$OA_EVENT", ctx.event_name())
        .replace("$OA_TOOL_NAME", ctx.tool_name.as_deref().unwrap_or(""))
        .replace("$OA_TOOL_ARGS", &ctx.tool_args_json())
        .replace("$OA_TOOL_RESULT", ctx.tool_result.as_deref().unwrap_or(""))
        .replace(
            "$OA_USER_MESSAGE",
            ctx.user_message.as_deref().unwrap_or(""),
        )
        .replace("$OA_WORKSPACE", &ctx.workspace_root_str())
}

/// 构建平台适配的 shell 命令
fn shell_command(cmd: &str, ctx: &HookContext) -> tokio::process::Command {
    #[cfg(unix)]
    {
        let mut c = tokio::process::Command::new("sh");
        c.arg("-c").arg(cmd);
        inject_hook_env(&mut c, ctx);
        c
    }
    #[cfg(windows)]
    {
        let mut c = tokio::process::Command::new("powershell");
        c.arg("-Command").arg(cmd);
        inject_hook_env(&mut c, ctx);
        c
    }
}

/// 注入 Hook 上下文环境变量
fn inject_hook_env(cmd: &mut tokio::process::Command, ctx: &HookContext) {
    cmd.env("OA_EVENT", ctx.event_name())
        .env("OA_TOOL_NAME", ctx.tool_name.as_deref().unwrap_or(""))
        .env("OA_TOOL_ARGS", ctx.tool_args_json())
        .env("OA_TOOL_RESULT", ctx.tool_result.as_deref().unwrap_or(""))
        .env(
            "OA_USER_MESSAGE",
            ctx.user_message.as_deref().unwrap_or(""),
        )
        .env("OA_WORKSPACE", ctx.workspace_root_str());
}
