//! Agent 工具 — 供 LLM 调用的子 Agent 调度工具。
//!
//! 实际执行在引擎层拦截（类似 ask_user_question / plan_write），
//! 这里的 call() 是哨兵实现，不会被直接调用。

use async_trait::async_trait;
use serde_json::{Value, json};

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct AgentTool;

impl AgentTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for AgentTool {
    fn name(&self) -> &'static str {
        "agent"
    }

    fn description(&self) -> &'static str {
        "启动子 Agent 处理复杂多步骤任务。\
         \n何时使用：需要广泛搜索代码库（3+ 次搜索）、多步骤实现任务、设计方案。\
         \n多个独立任务可并行调用多个 Agent（在同一条消息中）。\
         \n参数：\
         \n- description: 3-5 词简短描述\
         \n- prompt: 自包含任务描述（子 Agent 看不到主对话，所有必要信息必须在 prompt 中）\
         \n- subagent_type: 子 Agent 类型\
         \n  · explore: 只读工具（read_file/grep/glob/list_dir/web_search），只能搜索代码和定位\
         \n  · plan: explore 工具 + bash + manage_todo_list，用于设计方案，不能写文件\
         \n  · general-purpose: 所有工具（不含 agent），用于需要写文件的实现任务\
         \n- run_in_background: 后台运行（默认 false）"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "description": {
                    "type": "string",
                    "description": "3-5 词简短描述"
                },
                "prompt": {
                    "type": "string",
                    "description": "自包含任务描述（子 Agent 看不到主对话上下文）"
                },
                "subagent_type": {
                    "type": "string",
                    "enum": ["general-purpose", "explore", "plan"],
                    "description": "子 Agent 类型。explore=只读搜索，plan=设计不考虑写入，general-purpose=所有工具含写入"
                },
                "run_in_background": {
                    "type": "boolean",
                    "description": "后台运行（默认 false）"
                }
            },
            "required": ["description", "prompt", "subagent_type"]
        })
    }

    fn is_read_only(&self) -> bool {
        false
    }

    async fn call(&self, _ctx: ToolContext, _args: Value) -> ToolOutput {
        // 实际执行在引擎层拦截，这里不应被直接调用
        ToolOutput::error("Agent 工具由引擎内部处理")
    }
}
