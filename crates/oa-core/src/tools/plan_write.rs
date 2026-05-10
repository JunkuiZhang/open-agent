//! PlanWrite 工具 — 写入计划文件。
//!
//! 专门操作 .open-agent-plan.md，无需路径参数。
//! 引擎层拦截此工具调用，完成后前端自动刷新展示。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct PlanWriteTool;

impl PlanWriteTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for PlanWriteTool {
    fn name(&self) -> &'static str {
        "plan_write"
    }

    fn description(&self) -> &'static str {
        "写入或更新计划文件 (.open-agent-plan.md)。\
        \n\n何时使用: Plan 模式下制定计划后写入；\
        探索代码后更新计划内容。\
        \n\n参数: content — 计划文件的完整 Markdown 内容（会覆盖已有内容）。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "content": {
                    "type": "string",
                    "description": "计划文件的完整 Markdown 内容"
                }
            },
            "required": ["content"]
        })
    }

    fn is_read_only(&self) -> bool {
        false
    }

    /// 实际写入由引擎预检查循环处理（含 Plan 模式审查等待）。
    /// 此方法仅作为直接调用的回退路径。
    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
        if content.is_empty() {
            return ToolOutput::error("缺少必填参数：content");
        }
        let plan_path = ctx.workspace_root.join(crate::prompts::PLAN_FILENAME);
        match std::fs::write(&plan_path, content) {
            Ok(()) => ToolOutput::success(format!(
                "计划文件已写入：{}（{} 字符）",
                plan_path.display(),
                content.len()
            )),
            Err(e) => ToolOutput::error(format!("写入计划文件失败：{e}")),
        }
    }
}
