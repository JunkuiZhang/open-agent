//! 获取项目上下文工具。
//!
//! 扫描项目结构、Git 状态，返回结构化的项目上下文信息供 LLM 使用。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolOutput};

/// 获取项目上下文工具
pub struct ProjectContextTool {
    workspace_root: PathBuf,
}

impl ProjectContextTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self { workspace_root }
    }
}

#[async_trait]
impl Tool for ProjectContextTool {
    fn name(&self) -> &'static str {
        "get_project_context"
    }

    fn description(&self) -> &'static str {
        "获取当前项目的上下文信息：项目类型、文件结构、构建配置、Git 状态和最近提交。用于了解项目整体情况。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {},
            "required": []
        })
    }

    async fn call(&self, _args: Value) -> ToolOutput {
        let ctx = crate::project::context::build_context(&self.workspace_root);

        let mut output = String::new();
        output.push_str(&format!("项目根目录：{}\n", ctx.root));
        output.push_str(&format!("项目类型：{}\n", ctx.project_type));
        output.push_str(&format!("{}\n", ctx.file_summary));

        if let Some(ref git) = ctx.git_summary {
            output.push_str(&format!("\n{git}"));
        }

        ToolOutput::success(output)
    }
}
