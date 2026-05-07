//! 写入文件工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use crate::tools::validate_path;

pub struct WriteFileTool;

impl WriteFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for WriteFileTool {
    fn name(&self) -> &'static str {
        "write_file"
    }
    fn description(&self) -> &'static str {
        "创建新文件或完全覆盖已有文件。父目录不存在时自动创建。\
        \n\n何时使用: 创建新文件、完全重写文件内容。\
        \n\n何时不使用: 修改文件的特定部分请用 Edit——Edit 只改目标代码段，Write 会覆盖整个文件。\
        \n\n约束: 修改已有文件前必须先 Read 确认内容。不要创建不必要的文档文件（*.md、README 等）除非用户明确要求。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "文件的绝对路径" },
                "content": { "type": "string", "description": "要写入的文件内容" }
            },
            "required": ["path", "content"]
        })
    }

    fn is_file_writer(&self) -> bool {
        true
    }
    fn file_path_from_args<'a>(&self, args: &'a Value) -> Option<&'a str> {
        args.get("path").and_then(|v| v.as_str())
    }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let path_str = match args.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：path"),
        };
        let content = match args.get("content").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return ToolOutput::error("缺少必填参数：content"),
        };
        let path = match validate_path(path_str, &ctx.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        // dry_run 模式：读取已有文件内容，返回提议而不实际写入
        if ctx.dry_run {
            let original = if path.exists() {
                std::fs::read_to_string(&path).unwrap_or_default()
            } else {
                String::new()
            };
            let is_new = original.is_empty();
            let proposal = serde_json::json!({
                "dry_run": true,
                "file_path": path_str,
                "original": original,
                "new": content,
                "is_new_file": is_new,
            });
            return ToolOutput::success(proposal.to_string());
        }

        if let Some(parent) = path.parent() {
            if !parent.exists() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    return ToolOutput::error(format!("创建父目录失败：{e}"));
                }
            }
        }
        let is_new = !path.exists();
        match std::fs::write(&path, content) {
            Ok(()) => {
                let action = if is_new { "创建" } else { "覆盖" };
                ToolOutput::success(format!(
                    "成功{action}文件：{path_str}\n{} 行，{} 字节",
                    content.lines().count(),
                    content.len()
                ))
            }
            Err(e) => ToolOutput::error(format!("写入文件失败：{e}")),
        }
    }
}
