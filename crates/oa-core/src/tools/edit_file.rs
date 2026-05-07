//! 编辑文件工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use crate::tools::validate_path;

pub struct EditFileTool;

impl EditFileTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for EditFileTool {
    fn name(&self) -> &'static str {
        "edit_file"
    }
    fn description(&self) -> &'static str {
        "对文件执行精确的查找替换编辑。\
        \n\n何时使用: 修改已有文件的特定代码段。优先使用 Edit 而非 Write——Edit 只改目标部分，Write 会覆盖整个文件。\
        \n\n约束: old_string 必须在文件中唯一匹配。如果不唯一，增加更多上下文使其唯一。可使用 replace_all=true 替换全部出现（如重命名变量）。\
        \n\n技巧: 从 Read 输出中复制精确文本（含缩进），忽略行号前缀。\
        \n\n不要用此工具创建新文件——使用 Write。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "文件的绝对路径" },
                "old_string": { "type": "string", "description": "要替换的旧文本" },
                "new_string": { "type": "string", "description": "替换后的新文本" }
            },
            "required": ["path", "old_string", "new_string"]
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
        let old = match args.get("old_string").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolOutput::error("缺少必填参数：old_string"),
        };
        let new = match args.get("new_string").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolOutput::error("缺少必填参数：new_string"),
        };
        let path = match validate_path(path_str, &ctx.workspace_root) {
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
        let matches: Vec<_> = content.match_indices(old).collect();
        if matches.is_empty() {
            return ToolOutput::error(format!("未找到匹配的文本。"));
        }
        if matches.len() > 1 {
            return ToolOutput::error(format!(
                "匹配了 {} 处，请提供更精确的上下文。",
                matches.len()
            ));
        }
        let new_content = content.replacen(old, new, 1);

        // dry_run 模式：返回提议而不实际写入
        if ctx.dry_run {
            let proposal = serde_json::json!({
                "dry_run": true,
                "file_path": path_str,
                "original": content,
                "new": new_content,
                "is_new_file": false,
            });
            return ToolOutput::success(proposal.to_string());
        }

        match std::fs::write(&path, &new_content) {
            Ok(()) => ToolOutput::success(format!("成功编辑：{path_str}")),
            Err(e) => ToolOutput::error(format!("写入失败：{e}")),
        }
    }
}
