# open-agent EnterPlanMode / ExitPlanMode 设计文档

> 基于 Claude Code (cc-haha) 源码分析，适配 open-agent Rust 架构。
> 目标读者：实现者（Gemini / 其他 AI）。

---

## 1. 现状与差距

### 1.1 open-agent 现状

| 维度 | 现状 |
|------|------|
| 进入 Plan | 只能由**用户在界面手动切换** `permission_mode` 参数为 `"plan"` |
| 退出 Plan | `plan_write` 工具执行后弹审批对话框，用户点"批准"→ 自动切回 Edit 模式 |
| System Prompt | 静态 `plan.md` 通过 `include_str!` 注入，用 `build_system_prompt()` 拼接 |
| 计划文件 | `.open-agent-plan.md`，由 `plan_write` 工具写入 |
| 工具限制 | 引擎层 `is_plan_mode` 检查：拒绝 write/edit/bash 等修改工具 |

### 1.2 cc-haha 差距

| 维度 | cc-haha |
|------|---------|
| 进入 Plan | **模型主动调用 `EnterPlanMode` 工具**（需用户确认），系统判定 7 种场景触发 |
| 退出 Plan | **模型主动调用 `ExitPlanMode` 工具**，带 `allowedPrompts` 参数声明实现时要用的命令 |
| System Prompt | **动态注入 attachment**：`plan_mode` / `plan_mode_reentry` / `plan_mode_exit` 三种消息 |
| 计划文件 | `plan.md`，ExitPlanMode 时读取注入 tool_result 反馈 |
| 工作流 | 5 Phase 标准化：探索 → 方案设计 → Review → 写计划 → 退出 |
| 子 Agent 隔离 | Sub-agent 不能用 EnterPlanMode；队友模式走 mailbox 审批 |

---

## 2. 设计目标

1. 模型能**自主判断**是否进入 Plan 模式（`EnterPlanMode` 工具）
2. 进入后**动态注入** Plan 模式 System Prompt（非编译期静态注入）
3. 模型写完计划后**主动调用 `ExitPlanMode`** 请求审查
4. 保持**向后兼容**：用户手动切 Plan 模式仍可正常工作
5. Sub-agent 中**禁止** EnterPlanMode（防递归）

---

## 3. 架构设计

### 3.1 新增工具

#### EnterPlanMode 工具

```
工具名: enter_plan_mode
参数:   无
权限:   需要用户确认（requires_user_interaction = true）
行为:
  1. 检查当前是否已在 Plan 模式 → 是则返回 "已在 Plan 模式"
  2. 检查是否为 sub-agent → 是则返回错误
  3. 将 AgentConfig.permission_mode 设为 Plan
  4. 清除旧的 plan_mode_exit attachment（如果存在）
  5. 注入 plan_mode system reminder 到对话历史
  6. 返回 plan 模式工作流说明
```

#### ExitPlanMode 工具

```
工具名: exit_plan_mode
参数:
  - allowed_prompts: Option<Vec<AllowedPrompt>>  // 实现阶段需要的 Bash 命令声明
    - tool: "Bash"
    - prompt: "run tests" / "install dependencies" 等语义描述
行为:
  1. 读取 .open-agent-plan.md 内容
  2. 检查当前是否在 Plan 模式 → 否返回错误
  3. 请求用户确认（`requires_user_interaction = true`）
  4. 用户批准后：
     a. 将 permission_mode 切回进入前模式（pre_plan_mode）
     b. 注入 plan_mode_exit system reminder
     c. 将计划内容作为 tool_result 返回给模型
```

### 3.2 System Prompt 动态注入

当前 open-agent 的 `plan.md` 是静态编译注入。改为**动态 attachment 模式**：

#### 3.2.1 进入 Plan 模式时的注入 (`plan_mode` attachment)

当 `EnterPlanMode` 执行后，向对话历史注入一条 `<system-reminder>` 格式的 user 消息：

```markdown
Plan mode is active. You MUST NOT make any edits (except the plan file), 
run non-readonly tools, or make any changes to the system.

## Plan File Info
- 路径: {workspace}/.open-agent-plan.md
- 状态: {已存在 / 不存在}

## Plan Workflow

### Phase 1: Initial Understanding
- Focus on understanding the user's request by reading code
- Use Explore sub-agent for parallel reads
- Actively search for existing functions and patterns to reuse

### Phase 2: Design
- Launch Plan sub-agent(s) to design the approach
- Provide comprehensive context from Phase 1
- Default: at least 1 Plan agent

### Phase 3: Review
- Read critical files identified by agents
- Use ask_user_question to clarify ambiguities
- Ensure alignment with user's intent

### Phase 4: Final Plan
Write to .open-agent-plan.md:
- Context: why this change is needed
- Recommended approach only (not all alternatives)
- Files to modify (paths)
- Existing functions to reuse (with file:line)
- Verification: how to test end-to-end

### Phase 5: ExitPlanMode
Call exit_plan_mode when plan is ready for user approval.
End your turn ONLY with ask_user_question OR exit_plan_mode.
```

#### 3.2.2 重新进入 Plan 模式 (`plan_mode_reentry` attachment)

当用户手动切回 Plan 模式、且计划文件已存在时注入：

```markdown
## Re-entering Plan Mode

Plan file exists at {path}. Before new planning:
1. Read the existing plan file
2. If different task → start fresh, overwrite
3. If same task, continuing → modify existing plan, clean up outdated sections
4. Always edit the plan file before calling exit_plan_mode
```

#### 3.2.3 退出 Plan 模式 (`plan_mode_exit` attachment)

当 `ExitPlanMode` 被批准后注入：

```markdown
## Exited Plan Mode

You can now make edits, run tools, and take actions.
Plan file at {path} for reference.
```

### 3.3 权限模式状态机

新增 `pre_plan_mode` 字段，记录进入 Plan 前的模式：

```
┌──────────┐  EnterPlanMode   ┌──────────┐
│  Auto    │ ───────────────→ │  Plan    │
│  Edit    │                  │          │
└──────────┘                  └──────────┘
     ↑                             │
     │       ExitPlanMode          │
     └─────────────────────────────┘
              (恢复到 pre_plan_mode)
```

在 `AgentConfig` 中新增：

```rust
pub struct AgentConfig {
    // ... 现有字段 ...
    /// 进入 Plan 之前的权限模式，ExitPlanMode 时恢复
    #[serde(skip, default)]
    pub pre_plan_mode: Option<PermissionMode>,
}
```

### 3.4 工具注册与权限

```rust
// 注册为只读工具，但需要用户交互
impl Tool for EnterPlanModeTool {
    fn is_read_only(&self) -> bool { true }
    fn is_concurrency_safe(&self) -> bool { true }
    fn requires_user_interaction(&self) -> bool { true }  // 新增
}

impl Tool for ExitPlanModeTool {
    fn is_read_only(&self) -> bool { false }       // 读取+写入计划文件
    fn is_concurrency_safe(&self) -> bool { true } // 可与其他工具并行
    fn requires_user_interaction(&self) -> bool { true }
}
```

需要在 Tool trait 新增 `requires_user_interaction()` 方法（默认 false）。

### 3.5 Sub-agent 隔离

```rust
// EnterPlanMode::validate_input 中
fn validate_input(&self, ctx: &ToolContext) -> Result<(), String> {
    if ctx.is_sub_agent {
        return Err("EnterPlanMode 工具不能在子 Agent 中使用".into());
    }
    Ok(())
}
```

引擎需要在 `ToolContext` 中添加 `is_sub_agent: bool` 字段。

### 3.6 EnterPlanMode 的触发时机判断

cc-haha 在**工具 prompt 中**教模型判断何时触发，不是硬编码规则。open-agent 同样在工具的 description 中指导模型：

```
使用场景（主动调用）：
1. 新功能实现（多文件、多方案可选）
2. 多个有效方案（如缓存选 Redis / 内存 / 文件）
3. 影响已有行为的代码修改
4. 架构决策（如 WebSocket vs SSE）
5. 涉及 3+ 文件
6. 需求不清晰需要探索
7. 用户偏好影响方案选择

不使用场景：
- 单行修复（typo、bug）
- 新增单个函数（需求清晰）
- 用户给了详细指令
- 纯探索/研究任务（用 Explore agent）
```

---

## 4. 实施步骤

### Step 1: 扩展 Tool trait + ToolContext

**文件**: `crates/oa-core/src/tools/trait_def.rs`

- `ToolContext` 添加 `is_sub_agent: bool`（默认 false）
- `Tool` trait 添加 `fn requires_user_interaction(&self) -> bool { false }`
- `ToolMetadata` 添加 `requires_user_interaction` 字段

### Step 2: 新建 EnterPlanModeTool

**文件**: `crates/oa-core/src/tools/enter_plan_mode.rs`

```
Tool name: "enter_plan_mode"
Description: "请求进入 Plan 模式，用于复杂任务（多文件、架构决策等）"
Permission: requires_user_interaction = true
is_read_only: true
is_sub_agent_allowed: false

call():
  1. 检查 permission_mode == Plan → 返回 "已在 Plan 模式"
  2. 保存 pre_plan_mode = 当前 mode
  3. 设置 permission_mode = Plan
  4. 返回 plan 工作流指令文本
```

### Step 3: 新建 ExitPlanModeTool

**文件**: `crates/oa-core/src/tools/exit_plan_mode.rs`

```
Tool name: "exit_plan_mode"
Description: "退出 Plan 模式，提交计划供用户审查"
Permission: requires_user_interaction = true
is_read_only: false（会读计划文件）

input_schema:
  allowed_prompts: Option<Array<{tool, prompt}>>

call():
  1. 检查 permission_mode != Plan → 错误
  2. 读取 .open-agent-plan.md
  3. 触发审批 → 用户确认后：
     a. permission_mode = pre_plan_mode
     b. 返回计划内容作为 tool_result
```

### Step 4: 引擎层集成

**文件**: `crates/oa-core/src/agent/engine.rs`

- 拦截 `enter_plan_mode` 工具调用（类似现有 `plan_write` 拦截）：
  - 设置 `agent_config.permission_mode = PermissionMode::Plan`
  - 设置 `agent_config.pre_plan_mode = Some(旧模式)`
  - 注入 plan_mode system reminder 到 history
- 拦截 `exit_plan_mode` 工具调用：
  - 读取计划文件
  - 等待用户审批
  - 恢复 pre_plan_mode
  - 注入 plan_mode_exit system reminder
- Sub-agent 创建时设置 `ToolContext.is_sub_agent = true`

### Step 5: 注册工具 + 更新 System Prompt

**文件**: `crates/oa-core/src/tools/registry.rs`
- `with_all_tools()` 注册 `enter_plan_mode` 和 `exit_plan_mode`

**文件**: `crates/oa-core/src/prompts/plan.md`
- 更新为 Plan 模式的工具使用说明（引用 `enter_plan_mode` / `exit_plan_mode`）

**文件**: `crates/oa-tauri/src/commands/chat.rs`
- `build_system_prompt()` 中：当 Plan 模式且计划文件已存在时，注入 reentry 提示

### Step 6: 前端适配

**文件**: `src/components/settings/SettingsPanel.tsx`
- 权限模式下拉框支持所有三种模式（Auto / Edit / Plan）
- 添加提示文字："模型也可通过 EnterPlanMode 工具主动进入 Plan 模式"

---

## 5. 关键文件清单

| 文件 | 操作 | 说明 |
|------|------|------|
| `crates/oa-core/src/tools/trait_def.rs` | 修改 | ToolContext 加 is_sub_agent；Tool trait 加 requires_user_interaction |
| `crates/oa-core/src/tools/enter_plan_mode.rs` | **新建** | EnterPlanMode 工具实现 |
| `crates/oa-core/src/tools/exit_plan_mode.rs` | **新建** | ExitPlanMode 工具实现 |
| `crates/oa-core/src/tools/mod.rs` | 修改 | 注册新工具模块 |
| `crates/oa-core/src/tools/registry.rs` | 修改 | with_all_tools 注册两个新工具 |
| `crates/oa-core/src/agent/engine.rs` | 修改 | 拦截 enter/exit plan mode；注入 system reminder；设 ToolContext.is_sub_agent |
| `crates/oa-core/src/config/settings.rs` | 修改 | AgentConfig 加 pre_plan_mode |
| `crates/oa-core/src/prompts/plan.md` | 修改 | 更新 Plan 模式指令 |
| `crates/oa-tauri/src/commands/chat.rs` | 修改 | reentry 检测 + plan_mode 构建 |

---

## 6. 验证清单

1. **基本流程**: 用户发复杂任务 → 模型调 `enter_plan_mode` → 用户确认 → 模型探索/写计划 → 调 `exit_plan_mode` → 用户批准 → 模型开始实现
2. **向后兼容**: 用户手动切 Plan 模式 → 模型仍用 `plan_write` + 审批流程 → 正常工作
3. **Sub-agent 隔离**: Sub-agent 试图调 `enter_plan_mode` → 返回错误
4. **Reentry**: Plan 模式退出后再进入 → 注入 reentry 提示，包含已有计划文件路径
5. **重复进入防护**: 已在 Plan 模式调 `enter_plan_mode` → 返回"已在 Plan 模式"
6. **非 Plan 调 Exit**: 在 Auto/Edit 模式调 `exit_plan_mode` → 返回错误
7. **Token 消耗**: Plan 模式 System Prompt 注入后，确认 token 计数正确
