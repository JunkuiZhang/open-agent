//! ExitPlanMode 工具 — 模型请求退出 Plan 模式，提交计划供用户审查。
//!
//! 引擎层拦截执行，此处的 call() 是哨兵。

use async_trait::async_trait;
use serde_json::{Value, json};

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct ExitPlanModeTool;

impl ExitPlanModeTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for ExitPlanModeTool {
    fn name(&self) -> &'static str {
        "exit_plan_mode"
    }

    fn description(&self) -> &'static str {
        "退出 Plan 模式并提交计划供用户审查。\
         \n在 Plan 模式下完成设计方案后调用此工具。\
         \n参数 allowedPrompts 声明实现阶段需要使用的 Bash 命令（如 run tests、install dependencies），\
         用于后续权限审批。\
         \n调用后用户会审查计划，批准后自动切回之前的权限模式。"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "allowedPrompts": {
                    "type": "array",
                    "description": "实现阶段需要的 Bash 命令声明",
                    "items": {
                        "type": "object",
                        "properties": {
                            "tool": { "type": "string", "enum": ["Bash"] },
                            "prompt": { "type": "string", "description": "语义描述，如 run tests" }
                        },
                        "required": ["tool", "prompt"]
                    }
                }
            },
            "required": []
        })
    }

    fn requires_user_interaction(&self) -> bool {
        true
    }

    async fn call(&self, _ctx: ToolContext, _args: Value) -> ToolOutput {
        ToolOutput::error("ExitPlanMode 由引擎内部处理")
    }
}
