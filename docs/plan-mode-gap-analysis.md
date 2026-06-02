# Plan Mode 实现差距分析

> open-agent 当前实现 vs cc-haha 最佳实践，逐项对比 + 修复建议。
> 目标读者：实现者（Gemini / 其他 AI），按优先级排序。

---

## P0-1: System Reminder 工作流指令太简略

### 问题

`build_plan_mode_reminder()` 生成的工作流指令只有约 20 行、4 个简单步骤。缺少明确的数量指导、回合结束规则、以及 `plan_write` / `exit_plan_mode` 的使用时机说明。

### cc-haha 做法

**文件**: `cc-haha/src/utils/messages.ts:3207-3291` (`getPlanModeV2Instructions`)

完整 5 阶段工作流，关键差异：

1. **Phase 1** — 明确 Explore agent 数量上限和并行策略：
   ```
   Launch up to 3 Explore agents IN PARALLEL (single message, multiple tool calls)
   - Use 1 agent when isolated to known files
   - Use multiple agents when scope uncertain
   - Quality over quantity - 3 agents maximum
   ```

2. **Phase 2** — 明确 Plan agent 数量：
   ```
   Launch Plan agent(s) to design the implementation.
   You can launch up to 1 agent(s) in parallel.
   Default: Launch at least 1 Plan agent for most tasks.
   ```

3. **Phase 5** — 严格的回合结束规则（这是最关键的差异）：
   ```
   At the very end of your turn, once you have asked the user questions and are 
   happy with your final plan file - you should always call ExitPlanMode.
   This is critical - your turn should only end with either using the 
   AskUserQuestion tool OR calling ExitPlanMode. Do not stop unless it's for 
   these 2 reasons.
   
   Do NOT use AskUserQuestion to ask "Is this plan okay?" or "Should I proceed?" 
   - that's exactly what ExitPlanMode does.
   ```

4. Plan 文件格式有 4 种 A/B 实验变体（`cc-haha/src/utils/messages.ts:3156-3205`）：
   - `PLAN_PHASE4_CONTROL`（默认）— 要求 Context section
   - `PLAN_PHASE4_TRIM` — 一行 Context
   - `PLAN_PHASE4_CUT` — 不写 Context
   - `PLAN_PHASE4_CAP` — 硬限制 40 行

### open-agent 当前代码

**文件**: `crates/oa-core/src/agent/engine.rs:2289-2319`

```rust
fn build_plan_mode_reminder(workspace: &std::path::Path) -> String {
    format!(
        "<system-reminder>\n\
         Plan mode is active. ...\n\
         ## Plan Workflow\n\
         1. 探索代码，理解现有模式（用 Explore agent 并行读文件）\n\
         2. 设计方案（用 Plan agent），提供上下文\n\
         3. 写计划到 .open-agent-plan.md（Context / Files / Verification）\n\
         4. 调用 exit_plan_mode 提交审查\n\
         ...\n\
         End your turn ONLY with exit_plan_mode.\n\
         </system-reminder>",
        ...
    )
}
```

### 修复方向

扩展 `build_plan_mode_reminder()`：
- 加 Explore agent 数量指导（`up to 3, IN PARALLEL`）
- 加 Plan agent 数量指导（`at least 1`）
- 加强回合结束规则：**不能仅用文本说 "这个方案可以吗？" 必须用 exit_plan_mode**
- 加 plan 文件格式的硬性要求

---

## P0-2: Tool description 缺少示例和反面指引

### 问题

`enter_plan_mode` 的 `description()` 只有 bullet points，没有 **GOOD/BAD 示例**。LLM 对反面例子特别敏感——缺少会导致误触发（简单任务也进 Plan）或漏触发（复杂任务不规划）。

### cc-haha 做法

**文件**: `cc-haha/src/tools/EnterPlanModeTool/prompt.ts:23-98` (`getEnterPlanModeToolPromptExternal`)

完整的 When to Use / When NOT to Use，**每个条件都带具体示例**：

```
## When NOT to Use This Tool

Only skip EnterPlanMode for simple tasks:
- Single-line or few-line fixes (typos, obvious bugs, small tweaks)
- Adding a single function with clear requirements
- Tasks where the user has given very specific, detailed instructions
- Pure research/exploration tasks (use the Agent tool with explore agent instead)

## Examples

### GOOD - Use EnterPlanMode:
User: "Add user authentication to the app"
- Requires architectural decisions (session vs JWT, where to store tokens, middleware structure)

### BAD - Don't use EnterPlanMode:
User: "Fix the typo in the README"
- Straightforward, no planning needed

User: "What files handle routing?"
- Research task, not implementation planning
```

还有一个内部版（`getEnterPlanModeToolPromptAnt`，line 101-163），对使用门槛更高：
```
When in doubt, prefer starting work and using AskUserQuestion for specific 
questions over entering a full planning phase.
```

**文件**: `cc-haha/src/tools/ExitPlanModeTool/prompt.ts:6-29`

```
IMPORTANT: Only use this tool when the task requires planning the implementation 
steps of a task that requires writing code. For research tasks where you're 
gathering information, searching files, reading files or in general trying to 
understand the codebase - do NOT use this tool.
```

### open-agent 当前代码

**文件**: `crates/oa-core/src/tools/enter_plan_mode.rs:24-41`

```rust
fn description(&self) -> &'static str {
    "请求进入 Plan 模式。用于复杂任务需要先设计方案再执行的场景。\
     \n\n使用场景（主动调用）：\
     \n- 新功能实现（多文件、多方案可选）\
     \n- 多个有效方案需要比较（如缓存选 Redis / 内存 / 文件）\
     \n- ...
     \n\n不使用场景：\
     \n- 单行修复（typo、bugfix）\
     \n- 新增单个函数（需求清晰）\
     \n- 用户已给详细指令\
     \n- 纯探索/研究任务（用 Explore agent）\
     ..."
}
```

### 修复方向

- 在 `When NOT to Use` 和 `When to Use` 后各加 3 个**具体示例**（如 `User: "Fix the typo in the README" → Don't use`）
- 加 `If unsure whether to use it, err on the side of planning` 指引
- `exit_plan_mode` 的 description 加：`Don't use for pure research tasks` + 示例

---

## P1-1: 缺少 Plan Mode Reentry 机制

### 问题

当用户手动切到 Plan 模式（或重开对话）且计划文件已存在时，open-agent 只注入静态 `plan.md` 指令 + 计划文件内容。模型不知道自己是"重新进入" Plan 模式，可能：
1. 不读已有计划文件就开始新的
2. 读已有计划文件但不清楚是要继续还是重写

### cc-haha 做法

**文件**: `cc-haha/src/utils/messages.ts:3829-3846` (`plan_mode_reentry` case)

```typescript
case 'plan_mode_reentry': {
  const content = `## Re-entering Plan Mode

You are returning to plan mode after having previously exited it. 
A plan file exists at ${attachment.planFilePath} from your previous 
planning session.

**Before proceeding with any new planning, you should:**
1. Read the existing plan file to understand what was previously planned
2. Evaluate the user's current request against that plan
3. Decide how to proceed:
   - **Different task**: If the user's request is for a different task—
     even if it's similar or related—start fresh by overwriting the 
     existing plan
   - **Same task, continuing**: If this is explicitly a continuation or 
     refinement of the exact same task, modify the existing plan while 
     cleaning up outdated or irrelevant sections
4. Continue on with the plan process and most importantly you should 
   always edit the plan file one way or the other before calling 
   ExitPlanMode

Treat this as a fresh planning session. Do not assume the existing plan 
is relevant without evaluating it first.`
```

触发条件：用户手动切回 Plan 模式 + 计划文件存在。作为 `plan_mode_reentry` attachment 注入对话历史。

### open-agent 当前代码

**文件**: `crates/oa-core/src/prompts/plan.md`

静态注入 plan 模式指令，但没有 reentry 逻辑。计划文件内容在 `build_system_prompt` 中被注入为 `<plan>` 标签（`crates/oa-tauri/src/commands/chat.rs:734-736`）。

### 修复方向

- 在 `chat.rs` 的 `build_system_prompt()` 中：当 `permission_mode == Plan` 且计划文件**已存在**时，注入 `plan_mode_reentry` 风格的 system reminder（而非仅注入 `plan.md`）
- 或者在引擎 `enter_plan_mode` 拦截处，检测计划文件是否存在，选择不同的 system reminder

---

## P1-2: plan_write 与 exit_plan_mode 审批重复

### 问题

open-agent 中两条路径都触发审批：

```
模型 → plan_write（Plan 模式）→ 阻塞等审批 ─┐
                                             ├→ 用户看到两次审批弹窗
模型 → exit_plan_mode           → 阻塞等审批 ─┘
```

模型完全可能先写计划再用 exit_plan_mode 提交，用户被弹两次。

### cc-haha 做法

`plan_write`（cc-haha 中对应的本质是 `FileWriteTool` 或 `FileEditTool`）就是普通文件写入操作，**不触发审批**。

**只有 `ExitPlanMode` 触发审批流程**（`cc-haha/src/tools/ExitPlanModeTool/ExitPlanModeV2Tool.ts:221-238`）。

Plan 模式下的文件写入审批由 `ExitPlanModeV2Tool.checkPermissions()` 统一处理——它的 `requiresUserInteraction() = true`，在用户批准退出时顺便批准计划中的操作。

### open-agent 当前代码

**文件**: `crates/oa-core/src/agent/engine.rs:1348-1414` (`plan_write` 拦截)

```rust
// plan_write：Plan 模式下阻塞等审查
if call.function.name == "plan_write" {
    // ... 写文件 ...
    if self.agent_config.permission_mode != PermissionMode::Plan {
        // 非 Plan 模式：直接返回，不阻塞
        emitter.emit(AgentEvent::PlanUpdated);
        continue;
    }
    // Plan 模式：阻塞等待审查 ← 这里触发审批
    let (action, comment) = match self.request_plan_review().await { ... };
}
```

**文件**: `crates/oa-core/src/agent/engine.rs:1240-1331` (`exit_plan_mode` 拦截)

```rust
// exit_plan_mode：读计划文件 → 等待审查 ← 这里又触发审批
let (action, comment) = match self.request_plan_review().await { ... };
```

两条路径共享同一个 `request_plan_review()` 方法（`engine.rs:287-308`）。

### 修复方向

Plan 模式下 `plan_write` 不触发审批，只写文件 + 发出 `PlanUpdated` 事件。让 `exit_plan_mode` 成为唯一的审批触发点。在 `plan.md` 和 system reminder 中明确说明：

```
Use exit_plan_mode to submit your plan for review. Do NOT use plan_write 
and then immediately call exit_plan_mode — exit_plan_mode alone reads the 
plan file and triggers review.
```

---

## P2: 语言混用

### 问题

tool_result 和 system reminder 中英混用：

- `plan_mode_exit` attachment（`engine.rs:1283-1288`）：**英文** → `"## Exited Plan Mode\n\nYou can now make edits..."`
- `exit_plan_mode` tool_result（`engine.rs:1297`）：**中文** → `"计划已批准，权限模式已恢复。\n\n## 计划内容\n\n{plan_content}"`

### cc-haha 做法

统一用英文，attachment 和 tool_result 分工明确：

- `plan_mode_exit` attachment（`cc-haha/src/utils/messages.ts:3848-3858`）：纯英文 system reminder
- `ExitPlanModeV2Tool.mapToolResultToToolResultBlockParam`（`cc-haha/src/tools/ExitPlanModeTool/ExitPlanModeV2Tool.ts:419-492`）：英文 tool_result，**回显完整计划内容** + 路径 + 并行化建议

### 修复方向

统一为一种语言。建议保持与 cc-haha 一致的英文风格（当前 system.md / plan.md 已经是中文，工具交互层统一用英文没问题）。或者反过来全用中文——关键是不要混。

---

## 已验证正确的部分

以下部分与 cc-haha 一致或等价，不需要修改：

| 检查项 | 状态 | cc-haha 对应文件 |
|--------|------|-----------------|
| 工具注册为只读 + requiresUserInteraction | ✅ | `EnterPlanModeTool.ts:68-72` |
| Sub-agent 隔离（enter_plan_mode 在子 Agent 禁用） | ✅ | `EnterPlanModeTool.ts:78-80` |
| pre_plan_mode 状态保存与恢复 | ✅ | `ExitPlanModeV2Tool.ts:357-403` |
| approve / modify / reject 三种审查结果 | ✅ | `ExitPlanModeV2Tool.ts` + 前端审批对话框 |
| request_plan_review() 提取消除重复 | ✅ | open-agent 自创的优化 |
| `requires_user_interaction` 在 Tool trait | ✅ | `cc-haha/src/Tool.ts`（对应 `checkPermissions` behavior: 'ask'） |
| `pre_plan_mode` 在 AgentConfig | ✅ | `cc-haha/src/utils/permissions/`（对应 `toolPermissionContext.prePlanMode`） |

---

## 修复检查清单

```
□ P0-1: build_plan_mode_reminder() 扩展
  ├── 加 Explore agent 数量指导 (up to 3, IN PARALLEL)
  ├── 加 Plan agent 数量指导 (at least 1)
  ├── 加强回合结束规则 (exit_plan_mode OR ask_user_question only)
  └── 加 plan 文件格式的具体要求

□ P0-2: Tool description 加示例
  ├── enter_plan_mode: 加 3 个 GOOD example + 3 个 BAD example
  └── exit_plan_mode: 加 "not for research tasks" 警告

□ P1-1: Reentry 机制
  ├── 检测 Plan 模式 + 计划文件已存在
  └── 注入 plan_mode_reentry system reminder

□ P1-2: 审批去重
  ├── Plan 模式下 plan_write 不触发审批
  └── exit_plan_mode 成为唯一审批触发点

□ P2: 语言统一
  └── tool_result 和 attachment 统一语言
```
