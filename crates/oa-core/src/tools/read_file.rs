//! 读取文件工具。
//!
//! 读取指定路径的文件内容，支持 offset + limit 分页读取大文件。
//! 包含路径校验（防目录穿越）。

use async_trait::async_trait;
use serde_json::Value;
use super::trait_def::{Tool, ToolOutput};
use crate::tools::validate_path;

/// 读取文件工具
pub struct ReadFileTool {
    /// 允许的工作目录（文件必须在其中）
    workspace_root: std::path::PathBuf,
    /// 最大结果字符数（超出截断）
    max_output_chars: usize,
}

impl ReadFileTool {
    /// 创建新的读取文件工具
    pub fn new(workspace_root: std::path::PathBuf) -> Self {
        Self {
            workspace_root,
            max_output_chars: 8000,
        }
    }
}

#[async_trait]
impl Tool for ReadFileTool {
    fn name(&self) -> &'static str {
        "read_file"
    }

    fn description(&self) -> &'static str {
        "读取指定路径的文件内容。支持通过 offset 和 limit 参数分页读取大文件。返回带行号的文本内容。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "文件的绝对路径"
                },
                "offset": {
                    "type": "integer",
                    "description": "起始行号（从 0 开始），默认 0",
                    "default": 0
                },
                "limit": {
                    "type": "integer",
                    "description": "读取行数，默认 100",
                    "default": 100
                }
            },
            "required": ["path"]
        })
    }

    async fn call(&self, args: Value) -> ToolOutput {
        // 解析参数
        let path_str = match args.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：path"),
        };

        let offset = args
            .get("offset")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        let limit = args
            .get("limit")
            .and_then(|v| v.as_u64())
            .unwrap_or(100) as usize;

        // 路径校验
        let path = match validate_path(path_str, &self.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        // 检查文件是否存在
        if !path.exists() {
            return ToolOutput::error(format!("文件不存在：{path_str}"));
        }
        if !path.is_file() {
            return ToolOutput::error(format!("路径不是文件：{path_str}"));
        }

        // 读取文件
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(format!("读取文件失败：{e}")),
        };

        // 分页处理
        let lines: Vec<&str> = content.lines().collect();
        let total_lines = lines.len();
        let start = offset.min(total_lines);
        let end = (start + limit).min(total_lines);
        let selected = &lines[start..end];

        // 格式化输出（带行号）
        let mut output = String::new();
        for (i, line) in selected.iter().enumerate() {
            let line_num = start + i + 1; // 1-based 行号
            output.push_str(&format!("{line_num:6} | {line}\n"));
        }

        // 添加文件信息
        if start > 0 || end < total_lines {
            output.push_str(&format!(
                "\n--- 第 {start}-{end} 行，共 {total_lines} 行，offset={offset} limit={limit} ---"
            ));
        }

        // 截断过长的输出
        if output.len() > self.max_output_chars {
            let truncate_msg = format!(
                "\n... [结果在 {} 字符处截断，完整长度 {} 字符。请用 offset/limit 分批读取]",
                self.max_output_chars,
                output.len()
            );
            output.truncate(self.max_output_chars);
            output.push_str(&truncate_msg);
        }

        ToolOutput::success(output)
    }
}

