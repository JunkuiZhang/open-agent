//! 写入文件工具。
//!
//! 创建或覆盖指定路径的文件，包含路径校验。
//! 如果父目录不存在则自动创建。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolOutput};
use crate::tools::validate_path;

/// 写入文件工具
pub struct WriteFileTool {
    workspace_root: PathBuf,
}

impl WriteFileTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self { workspace_root }
    }
}

#[async_trait]
impl Tool for WriteFileTool {
    fn name(&self) -> &'static str {
        "write_file"
    }

    fn description(&self) -> &'static str {
        "创建或覆盖指定路径的文件。如果父目录不存在则自动创建。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "文件的绝对路径"
                },
                "content": {
                    "type": "string",
                    "description": "要写入的文件内容"
                }
            },
            "required": ["path", "content"]
        })
    }

    async fn call(&self, args: Value) -> ToolOutput {
        let path_str = match args.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：path"),
        };
        let content = match args.get("content").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return ToolOutput::error("缺少必填参数：content"),
        };

        let path = match validate_path(path_str, &self.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        // 创建父目录
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    return ToolOutput::error(format!("创建父目录失败：{e}"));
                }
            }
        }

        // 检查是否覆盖
        let is_new = !path.exists();
        match std::fs::write(&path, content) {
            Ok(()) => {
                let action = if is_new { "创建" } else { "覆盖" };
                let lines = content.lines().count();
                let bytes = content.len();
                ToolOutput::success(format!(
                    "成功{action}文件：{path_str}\n{lines} 行，{bytes} 字节"
                ))
            }
            Err(e) => ToolOutput::error(format!("写入文件失败：{e}")),
        }
    }
}
