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

use super::trait_def::{Tool, ToolContext, ToolOutput};

/// Shell 命令执行工具
pub struct BashTool {
    max_output_chars: usize,
}

impl BashTool {
    pub fn new() -> Self {
        Self {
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
        // 两个平台的描述仅 Git 提交多行消息格式不同：
        // Unix 用 heredoc，Windows 用 PowerShell Here-String
        #[cfg(unix)]
        {
            "\
            执行 shell 命令并返回 stdout、stderr 和退出码。\
            \n\n何时使用: 运行构建/测试/格式化命令、安装依赖、启动开发服务器、执行项目特定脚本。\
            \n\n何时不使用: 不要用 Bash 执行已有专用工具的功能——使用 Read 读文件、Edit/Write 文件、Grep 搜代码、Glob 找文件。\
            \n\n## Git 提交\
            \n- 仅当用户明确要求时才提交。提交前先 git status + git diff 检查变更。\
            \n- 优先创建新 commit 而非 amend。不要 force push 到 main/master。不要跳过 hooks。\
            \n- 提交信息用中文描述 Why 而非 What。多行消息用 heredoc 格式，末尾附加署名行：\
            \n  ```bash\
            \n  git commit -m \"$(cat <<'EOF'\
            \n  简短标题（50 字内）\
            \n  \
            \n  详细说明。\
            \n  \
            \n  Co-Authored-By: Open-Agent <noreply@open-agent.dev>\
            \n  EOF\
            \n  )\"\
            \n  ```\
            \n\n工作目录: 使用绝对路径。命令在工作区根目录执行。\
            \n\n超时: 默认 30 秒，长任务可通过 timeout 参数延长。"
        }
        #[cfg(windows)]
        {
            "\
            执行 shell 命令并返回 stdout、stderr 和退出码。\
            \n\n何时使用: 运行构建/测试/格式化命令、安装依赖、启动开发服务器、执行项目特定脚本。\
            \n\n何时不使用: 不要用 Bash 执行已有专用工具的功能——使用 Read 读文件、Edit/Write 文件、Grep 搜代码、Glob 找文件。\
            \n\n## Git 提交\
            \n- 仅当用户明确要求时才提交。提交前先 git status + git diff 检查变更。\
            \n- 优先创建新 commit 而非 amend。不要 force push 到 main/master。不要跳过 hooks。\
            \n- 提交信息用中文描述 Why 而非 What。多行消息用 PowerShell Here-String 格式，末尾附加署名行：\
            \n  ```powershell\
            \n  git commit -m @'\
            \n  简短标题（50 字内）\
            \n  \
            \n  详细说明。\
            \n  \
            \n  Co-Authored-By: Open-Agent <noreply@open-agent.dev>\
            \n  '@\
            \n  ```\
            \n\n工作目录: 使用绝对路径。命令在工作区根目录执行。\
            \n\n超时: 默认 30 秒，长任务可通过 timeout 参数延长。"
        }
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "要执行的 shell 命令。使用绝对路径。带副作用的命令（rm -rf, git push --force）需特别谨慎。"
                },
                "timeout": {
                    "type": "integer",
                    "description": "超时时间（毫秒），默认 30000（30秒）。构建/测试等长任务建议设置更长超时。",
                    "default": 30000
                }
            },
            "required": ["command"]
        })
    }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let command_str = match args.get("command").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return ToolOutput::error("缺少必填参数：command"),
        };

        let timeout_ms = args
            .get("timeout")
            .and_then(|v| v.as_u64())
            .unwrap_or(ctx.timeout_ms);

        let child = match Self::spawn_command(&command_str, &ctx.workspace_root) {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(format!("命令启动失败：{e}")),
        };

        let pid = child.id().unwrap_or(0);

        // wait_with_output 会持续 drain stdout/stderr，避免 pipe 填满导致子进程卡住。
        let outcome =
            tokio::time::timeout(Duration::from_millis(timeout_ms), child.wait_with_output()).await;

        match outcome {
            Ok(Ok(output)) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);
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
                ToolOutput::error(format!(
                    "命令执行超时（{timeout_ms}ms）：{command_str}。进程组已终止。"
                ))
            }
        }
    }
}

impl BashTool {
    /// 启动 shell 命令，平台感知 Shell 选择
    fn spawn_command(cmd: &str, cwd: &PathBuf) -> Result<tokio::process::Child, std::io::Error> {
        #[cfg(unix)]
        let mut command = {
            let mut c = Command::new("sh");
            c.arg("-c").arg(cmd);
            c
        };

        // Windows：使用 PowerShell（Win7+ 自带），-Command 支持更好的引号处理
        #[cfg(windows)]
        let mut command = {
            let mut c = Command::new("powershell");
            c.arg("-Command").arg(cmd);
            c
        };

        command
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());

        // Unix：创建新的进程组，以便超时时清理整个进程树
        #[cfg(unix)]
        {
            unsafe {
                command.pre_exec(|| {
                    libc::setpgid(0, 0);
                    Ok(())
                });
            }
        }

        // Windows：CREATE_NEW_PROCESS_GROUP，使 pid == PGID
        #[cfg(windows)]
        {
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
            command.creation_flags(CREATE_NEW_PROCESS_GROUP);
        }

        command.kill_on_drop(true).spawn()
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

#[cfg(windows)]
fn kill_process_group(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle != std::ptr::null_mut() {
            TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

#[cfg(windows)]
fn kill_process_group_force(pid: u32) {
    // Windows 只有一种终止方式（TerminateProcess 已是强制）
    kill_process_group(pid);
}

/// 截断字符串，保留前 max_len 个字符
fn truncate(s: &str, max_len: usize) -> String {
    s.chars().take(max_len).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::Tool;
    use tempfile::TempDir;

    fn ctx(root: PathBuf) -> ToolContext {
        ToolContext {
            workspace_root: root,
            timeout_ms: 30_000,
            dry_run: false,
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn captures_large_stdout_without_deadlock() {
        let tmp = TempDir::new().expect("temp dir");
        let tool = BashTool::new();
        let result = tool
            .call(
                ctx(tmp.path().to_path_buf()),
                serde_json::json!({
                    "command": "yes line | head -n 20000",
                    "timeout": 5000,
                }),
            )
            .await;

        assert!(!result.is_error, "{}", result.content);
        assert!(result.content.contains("stdout:"));
        assert!(result.content.contains("stdout 在 10000 字符处截断"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn non_zero_exit_is_error() {
        let tmp = TempDir::new().expect("temp dir");
        let tool = BashTool::new();
        let result = tool
            .call(
                ctx(tmp.path().to_path_buf()),
                serde_json::json!({ "command": "exit 7", "timeout": 5000 }),
            )
            .await;

        assert!(result.is_error);
        assert!(result.content.contains("退出码：7"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn timeout_marks_result_as_error() {
        let tmp = TempDir::new().expect("temp dir");
        let tool = BashTool::new();
        let result = tool
            .call(
                ctx(tmp.path().to_path_buf()),
                serde_json::json!({ "command": "sleep 2", "timeout": 100 }),
            )
            .await;

        assert!(result.is_error);
        assert!(result.content.contains("命令执行超时"));
    }
}
