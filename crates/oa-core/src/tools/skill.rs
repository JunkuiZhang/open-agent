//! Skill 工具 — 供 LLM 调用的技能激活工具。
//!
//! 模型调用此工具来激活某个 skill（如 `commit`、`review`），
//! 引擎层拦截后将 skill body 注入为工具结果，模型按 body 指令执行。
//! 实际执行在引擎层完成，这里的 call() 是哨兵实现。

use async_trait::async_trait;
use serde_json::{Value, json};

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct SkillTool;

impl SkillTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for SkillTool {
    fn name(&self) -> &'static str {
        "skill"
    }

    fn description(&self) -> &'static str {
        "激活一个技能（skill）来获取该技能的完整指令。\
         \n何时使用：当前有可用技能列表，且用户意图匹配某个技能的 description 时。\
         \n参数 name：要激活的技能名称（kebab-case）。\
         \n激活后该技能的完整工作流指令会展开，按指令逐步执行即可。\
         \n每个技能激活一次就够了，不要重复激活同一个技能。"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "要激活的技能名称（kebab-case，与技能列表中一致）"
                }
            },
            "required": ["name"]
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn call(&self, _ctx: ToolContext, _args: Value) -> ToolOutput {
        // 实际执行在引擎层拦截，这里不应被直接调用
        ToolOutput::error("Skill 工具由引擎内部处理")
    }
}
