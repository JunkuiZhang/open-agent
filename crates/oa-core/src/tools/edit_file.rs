//! 编辑文件工具。
//!
//! 支持查找替换（old_string → new_string）。
//! 使用精确字符串匹配，确保编辑的准确性。
//! old_string 在文件中必须唯一匹配。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolOutput};
use crate::tools::validate_path;

/// 编辑文件工具
pub struct EditFileTool {
    workspace_root: PathBuf,
}

impl EditFileTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self { workspace_root }
    }
}

#[async_trait]
impl Tool for EditFileTool {
    fn name(&self) -> &'static str {
        "edit_file"
    }

    fn description(&self) -> &'static str {
        "对文件执行精确的查找替换编辑。old_string 必须在文件中唯一匹配，否则操作将被拒绝。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "文件的绝对路径"
                },
                "old_string": {
                    "type": "string",
                    "description": "要替换的旧文本（必须在文件中唯一匹配）"
                },
                "new_string": {
                    "type": "string",
                    "description": "替换后的新文本"
                }
            },
            "required": ["path", "old_string", "new_string"]
        })
    }

    async fn call(&self, args: Value) -> ToolOutput {
        let path_str = match args.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：path"),
        };
        let old_string = match args.get("old_string").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolOutput::error("缺少必填参数：old_string"),
        };
        let new_string = match args.get("new_string").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolOutput::error("缺少必填参数：new_string"),
        };

        let path = match validate_path(path_str, &self.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        if !path.exists() {
            return ToolOutput::error(format!("文件不存在：{path_str}"));
        }

        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(format!("读取文件失败：{e}")),
        };

        // 统计匹配次数
        let matches: Vec<_> = content.match_indices(old_string).collect();

        if matches.is_empty() {
            return ToolOutput::error(format!(
                "未找到匹配的文本。old_string 在文件 {path_str} 中不存在。"
            ));
        }

        if matches.len() > 1 {
            let positions: Vec<_> = matches.iter().map(|(pos, _)| pos).collect();
            return ToolOutput::error(format!(
                "old_string 在文件中匹配了 {} 处（位置：{:?}）。请提供更精确的上下文以确保唯一匹配。",
                matches.len(),
                positions
            ));
        }

        let new_content = content.replacen(old_string, new_string, 1);

        match std::fs::write(&path, &new_content) {
            Ok(()) => {
                let old_lines = old_string.lines().count();
                let new_lines = new_string.lines().count();
                ToolOutput::success(format!(
                    "成功编辑文件：{path_str}\n替换 {old_lines} 行为 {new_lines} 行"
                ))
            }
            Err(e) => ToolOutput::error(format!("写入文件失败：{e}")),
        }
    }
}
