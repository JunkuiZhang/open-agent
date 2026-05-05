//! Shell 命令执行工具。
//!
//! 通过 tokio::process::Command 执行 shell 命令。
//! 可配置超时，返回 stdout、stderr 和退出码。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;
use tokio::process::Command;

use super::trait_def::{Tool, ToolOutput};

/// Shell 命令执行工具
pub struct BashTool {
    /// 工作目录
    workspace_root: PathBuf,
    /// 默认超时（毫秒）
    default_timeout_ms: u64,
    /// 最大输出字符数
    max_output_chars: usize,
}

impl BashTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            default_timeout_ms: 30_000,
            max_output_chars: 10_000,
        }
    }
}

#[async_trait]
impl Tool for BashTool {
    fn name(&self) -> &'static str {
        "bash"
    }

    fn description(&self) -> &'static str {
        "执行 shell 命令并返回 stdout、stderr 和退出码。命令在项目工作目录下执行。默认超时 30 秒。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "要执行的 shell 命令"
                },
                "timeout": {
                    "type": "integer",
                    "description": "超时时间（毫秒），默认 30000",
                    "default": 30000
                }
            },
            "required": ["command"]
        })
    }

    async fn call(&self, args: Value) -> ToolOutput {
        let command_str = match args.get("command").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return ToolOutput::error("缺少必填参数：command"),
        };

        let timeout_ms = args
            .get("timeout")
            .and_then(|v| v.as_u64())
            .unwrap_or(self.default_timeout_ms);

        // 使用 shell 执行命令
        let result = Command::new("sh")
            .arg("-c")
            .arg(command_str)
            .current_dir(&self.workspace_root)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .output();

        // 带超时的执行
        let output = match tokio::time::timeout(
            Duration::from_millis(timeout_ms),
            result,
        )
        .await
        {
            Ok(Ok(out)) => out,
            Ok(Err(e)) => return ToolOutput::error(format!("命令执行失败：{e}")),
            Err(_) => {
                return ToolOutput::error(format!(
                    "命令执行超时（{timeout_ms}ms）：{command_str}"
                ))
            }
        };

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        // 构建结果
        let mut result = String::new();
        result.push_str(&format!("退出码：{exit_code}\n"));

        if !stdout.is_empty() {
            let truncated = truncate(&stdout, self.max_output_chars);
            result.push_str(&format!("stdout:\n{truncated}\n"));
            if truncated.len() < stdout.len() {
                result.push_str(&format!(
                    "... [stdout 在 {} 字符处截断，完整 {} 字符]\n",
                    self.max_output_chars,
                    stdout.len()
                ));
            }
        }
        if !stderr.is_empty() {
            let truncated = truncate(&stderr, self.max_output_chars);
            result.push_str(&format!("stderr:\n{truncated}\n"));
            if truncated.len() < stderr.len() {
                result.push_str(&format!(
                    "... [stderr 在 {} 字符处截断，完整 {} 字符]\n",
                    self.max_output_chars,
                    stderr.len()
                ));
            }
        }

        ToolOutput {
            content: result,
            is_error: exit_code != 0,
        }
    }
}

/// 截断字符串，保留前 max_len 个字符
fn truncate(s: &str, max_len: usize) -> String {
    s.chars().take(max_len).collect()
}
