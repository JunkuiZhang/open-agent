//! EnterPlanMode 工具 — 模型主动请求进入 Plan 模式。
//!
//! 引擎层拦截执行，此处的 call() 是哨兵。

use async_trait::async_trait;
use serde_json::{Value, json};

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct EnterPlanModeTool;

impl EnterPlanModeTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for EnterPlanModeTool {
    fn name(&self) -> &'static str {
        "enter_plan_mode"
    }

    fn description(&self) -> &'static str {
        "请求进入 Plan 模式。用于复杂任务需要先设计方案再执行的场景。\
         \n\n使用场景（主动调用）：\
         \n- 新功能实现（多文件、多方案可选）\
         \n- 多个有效方案需要比较（如缓存选 Redis / 内存 / 文件）\
         \n- 影响已有行为的代码修改\
         \n- 架构决策（如 WebSocket vs SSE）\
         \n- 涉及 3+ 文件的变更\
         \n- 需求不清晰需要先探索代码\
         \n- 用户偏好影响方案选择\
         \n\n不使用场景：\
         \n- 单行修复（typo、bugfix）\
         \n- 新增单个函数（需求清晰）\
         \n- 用户已给详细指令\
         \n- 纯探索/研究任务（用 Explore agent）\
         \n\n注意：Plan 模式下只能读文件、写计划文件和任务列表，禁止修改代码。\
         子 Agent 中不能调用此工具。\
         \n\n## 示例\n\
         \nGOOD — 调用 enter_plan_mode：\
         \n- 用户：添加用户认证 — 涉及 session/JWT 选型、中间件、多文件\
         \n- 用户：实现 dark mode — 架构决策多、涉及大量组件\
         \n- 用户：重构数据库查询 — 影响已有行为，需设计方案\
         \n\nBAD — 不要调用 enter_plan_mode：\
         \n- 用户：fix README typo — 单行修复\
         \n- 用户：add console.log to debug — 简单加一行\
         \n- 用户：哪些文件处理路由？ — 纯探索任务（用 Explore agent）\
         \n\n如果不确定是否需要，先开始工作——用 ask_user_question 问具体问题，\
         而非直接进入 Plan 模式。"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {},
            "required": []
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }
    fn requires_user_interaction(&self) -> bool {
        true
    }

    async fn call(&self, _ctx: ToolContext, _args: Value) -> ToolOutput {
        ToolOutput::error("EnterPlanMode 由引擎内部处理")
    }
}
