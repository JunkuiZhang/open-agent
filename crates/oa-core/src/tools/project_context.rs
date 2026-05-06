//! 获取项目上下文工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct ProjectContextTool;

impl ProjectContextTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for ProjectContextTool {
    fn name(&self) -> &'static str {
        "get_project_context"
    }
    fn description(&self) -> &'static str {
        "获取当前项目的上下文信息：项目类型、文件结构、构建配置、Git 状态和最近提交。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({ "type": "object", "properties": {}, "required": [] })
    }

    fn is_read_only(&self) -> bool {
        true
    }
    async fn call(&self, ctx: ToolContext, _args: Value) -> ToolOutput {
        let c = crate::project::context::build_context(&ctx.workspace_root);
        let mut out = format!(
            "项目根目录：{}\n项目类型：{}\n{}\n",
            c.root, c.project_type, c.file_summary
        );
        if let Some(g) = &c.git_summary {
            out.push_str(&format!("\n{g}"));
        }
        ToolOutput::success(out)
    }
}
