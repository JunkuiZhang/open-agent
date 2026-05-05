//! Shell 命令执行工具。
//!
//! 通过 tokio::process::Command 执行 shell 命令。
//! 使用进程组机制确保超时时整个进程树被干净清理。
//! 可配置超时，返回 stdout、stderr 和退出码。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

use super::trait_def::{Tool, ToolOutput};

/// Shell 命令执行工具
pub struct BashTool {
    workspace_root: PathBuf,
    default_timeout_ms: u64,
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

        // 使用进程组运行命令，确保超时时可清理整个进程树
        let mut child = match Self::spawn_command(&command_str, &self.workspace_root) {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(format!("命令启动失败：{e}")),
        };

        let pid = child.id().unwrap_or(0);

        // 带超时的等待
        let outcome = tokio::time::timeout(Duration::from_millis(timeout_ms), child.wait()).await;

        match outcome {
            Ok(Ok(status)) => {
                let (stdout, stderr) = Self::read_output(&mut child).await;
                let exit_code = status.code().unwrap_or(-1);
                Self::build_result(exit_code, &stdout, &stderr, self.max_output_chars)
            }
            Ok(Err(e)) => ToolOutput::error(format!("命令执行失败：{e}")),
            Err(_) => {
                // 超时：终止整个进程组
                kill_process_group(pid);
                // 等待短暂时间后强制终止
                tokio::time::sleep(Duration::from_millis(100)).await;
                kill_process_group_force(pid);
                // 尝试收集子进程最终状态
                let _ = child.start_kill();
                ToolOutput::error(format!(
                    "命令执行超时（{timeout_ms}ms）：{command_str}。进程组已终止。"
                ))
            }
        }
    }
}

impl BashTool {
    fn spawn_command(cmd: &str, cwd: &PathBuf) -> Result<tokio::process::Child, std::io::Error> {
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg(cmd)
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());

        // Unix：创建新的进程组，以便超时时清理整个进程树
        #[cfg(unix)]
        {
            unsafe {
                command.pre_exec(|| {
                    // 创建新的进程组 (PGID = PID)
                    libc::setpgid(0, 0);
                    Ok(())
                });
            }
        }

        // Windows：CREATE_NEW_PROCESS_GROUP
        #[cfg(windows)]
        {
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
            use std::os::windows::process::CommandExt;
            command.creation_flags(CREATE_NEW_PROCESS_GROUP);
        }

        command.kill_on_drop(true).spawn()
    }

    async fn read_output(child: &mut tokio::process::Child) -> (String, String) {
        use tokio::io::AsyncReadExt;

        let mut stdout_buf = Vec::new();
        let mut stderr_buf = Vec::new();

        if let Some(mut o) = child.stdout.take() {
            let _ = o.read_to_end(&mut stdout_buf).await;
        }
        if let Some(mut e) = child.stderr.take() {
            let _ = e.read_to_end(&mut stderr_buf).await;
        }

        (
            String::from_utf8_lossy(&stdout_buf).to_string(),
            String::from_utf8_lossy(&stderr_buf).to_string(),
        )
    }

    fn build_result(exit_code: i32, stdout: &str, stderr: &str, max_chars: usize) -> ToolOutput {
        let mut result = String::new();
        result.push_str(&format!("退出码：{exit_code}\n"));

        if !stdout.is_empty() {
            let truncated = truncate(stdout, max_chars);
            result.push_str(&format!("stdout:\n{truncated}\n"));
            if truncated.len() < stdout.len() {
                result.push_str(&format!(
                    "... [stdout 在 {max_chars} 字符处截断，完整 {} 字符]\n",
                    stdout.len()
                ));
            }
        }
        if !stderr.is_empty() {
            let truncated = truncate(stderr, max_chars);
            result.push_str(&format!("stderr:\n{truncated}\n"));
            if truncated.len() < stderr.len() {
                result.push_str(&format!(
                    "... [stderr 在 {max_chars} 字符处截断，完整 {} 字符]\n",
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

/// 向进程组发送 SIGTERM
#[cfg(unix)]
fn kill_process_group(pid: u32) {
    unsafe {
        libc::kill(-(pid as i32), libc::SIGTERM);
    }
}

/// 向进程组发送 SIGKILL（强制终止）
#[cfg(unix)]
fn kill_process_group_force(pid: u32) {
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
}

#[cfg(not(unix))]
fn kill_process_group(_pid: u32) {}

#[cfg(not(unix))]
fn kill_process_group_force(_pid: u32) {}

/// 截断字符串，保留前 max_len 个字符
fn truncate(s: &str, max_len: usize) -> String {
    s.chars().take(max_len).collect()
}
