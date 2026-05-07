//! 读取文件工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use crate::tools::validate_path;

pub struct ReadFileTool {
    max_output_chars: usize,
}

impl ReadFileTool {
    pub fn new() -> Self {
        Self {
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
        "读取文件的全部或部分内容，返回带行号的文本。\
        \n\n何时使用: 查阅文件内容、理解代码逻辑、获取 Edit 所需的精确文本（含缩进）。\
        \n\n何时不使用: 不要用 Read 搜索代码——使用 Grep。不要用 Read 查找文件——使用 Glob。\
        \n\n分页: 大文件通过 offset（起始行，默认 0）和 limit（读取行数，默认 100）分页读取。\
        \n\n限制: 单次输出上限 8000 字符，超出自动截断。完整文件需多次分页读取。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "文件的绝对路径" },
                "offset": { "type": "integer", "description": "起始行号（从 0 开始），默认 0", "default": 0 },
                "limit": { "type": "integer", "description": "读取行数，默认 100", "default": 100 }
            },
            "required": ["path"]
        })
    }

    fn is_read_only(&self) -> bool {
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
        let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100) as usize;
        let path = match validate_path(path_str, &ctx.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };
        if !path.exists() {
            return ToolOutput::error(format!("文件不存在：{path_str}"));
        }
        if !path.is_file() {
            return ToolOutput::error(format!("路径不是文件：{path_str}"));
        }
        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(format!("读取文件失败：{e}")),
        };
        let lines: Vec<&str> = content.lines().collect();
        let total = lines.len();
        let start = offset.min(total);
        let end = (start + limit).min(total);
        let mut out = String::new();
        for (i, line) in lines[start..end].iter().enumerate() {
            out.push_str(&format!("{:6} | {}\n", start + i + 1, line));
        }
        if start > 0 || end < total {
            out.push_str(&format!("\n--- 第 {start}-{end} 行，共 {total} 行 ---"));
        }
        if out.len() > self.max_output_chars {
            // 回退到最近的合法 UTF-8 字符边界，避免多字节字符中间截断导致 panic
            let mut end = self.max_output_chars;
            while end > 0 && !out.is_char_boundary(end) {
                end -= 1;
            }
            out.truncate(end);
            out.push_str(&format!("\n... [结果在 {} 字符处截断]", end));
        }
        ToolOutput::success(out)
    }
}
