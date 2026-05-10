# Multi-Agent System Design

参考 Claude Code 的 Agent 工具，为 Open-Agent 实现多 Agent 系统。

## 当前架构

单 Agent：`AgentEngine` (`crates/oa-core/src/agent/engine.rs`) 每次用户消息创建一个实例，运行 think-act-observe 循环后销毁。没有子 Agent 机制。

关键文件：
- `crates/oa-core/src/agent/engine.rs` — AgentEngine，~1358 行
- `crates/oa-core/src/agent/state.rs` — AgentState 状态机
- `crates/oa-core/src/tools/registry.rs` — ToolRegistry，HashMap<String, Box<dyn Tool>>
- `crates/oa-core/src/tools/trait_def.rs` — Tool trait 定义
- `crates/oa-tauri/src/commands/chat.rs` — send_message 入口，创建引擎
- `crates/oa-tauri/src/state.rs` — TauriEventEmitter，映射 AgentEvent 到前端事件

## 目标架构

```
用户消息 → AgentEngine (主)
              ├─ LLM 思考 → 调用工具（含 Agent 工具）
              ├─ Agent 工具被引擎拦截（类似 ask_user_question/plan_write 的处理方式）
              │     ├─ 创建子 AgentEngine（独立实例，受限工具集）
              │     ├─ 运行子 Agent think-act-observe 循环
              │     └─ 返回结果文本给主 Agent
              └─ 主 Agent 继续循环 → 最终回复
```

## 需要新增的文件

### 1. `crates/oa-core/src/agent/sub_agent.rs`

子 Agent 类型定义、配置、system prompt 后缀、执行逻辑。

### 2. `crates/oa-core/src/tools/agent.rs`

AgentTool — 供 LLM 调用的工具定义（name="agent"），实际执行在引擎层拦截。

## 需要修改的文件

| 文件 | 改动 |
|------|------|
| `crates/oa-core/src/agent/mod.rs` | 新增 `pub mod sub_agent;` |
| `crates/oa-core/src/agent/engine.rs` | AgentEvent 新增两个 variant；pre-approval loop 中拦截 agent 工具；新增 `run_sub_agent()` 方法 |
| `crates/oa-core/src/tools/mod.rs` | 新增 `pub mod agent;` |
| `crates/oa-core/src/tools/registry.rs` | Box<dyn Tool> → Arc<dyn Tool>；新增 `filter()` 方法 |
| `crates/oa-core/src/prompts/system.md` | 新增 Agent 工具使用说明 |
| `crates/oa-tauri/src/state.rs` | TauriEventEmitter::emit() 新增 SubAgentStarted/SubAgentCompleted 分支 |
| `crates/oa-tauri/src/events.rs` | 新增两个事件名常量 |

---

## 详细实现步骤

### Step 1: ToolRegistry 重构 — Box → Arc

**目标**：使工具实例可在注册表间共享（filter() 零拷贝）。

**文件**：`crates/oa-core/src/tools/registry.rs`

```rust
use std::sync::Arc;

pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        self.tools.insert(tool.name().to_string(), Arc::new(tool));
    }

    /// 返回仅包含指定工具的新注册表（用于子 Agent 工具限制）
    pub fn filter(&self, allowed: &[&str]) -> Self {
        let tools: HashMap<_, _> = self
            .tools
            .iter()
            .filter(|(name, _)| allowed.contains(&name.as_str()))
            .map(|(k, v)| (k.clone(), Arc::clone(v)))
            .collect();
        Self { tools }
    }
}
```

所有 `Box::new(tool)` → `Arc::new(tool)`。

### Step 2: SubAgentType + System Prompts

**文件**：`crates/oa-core/src/agent/sub_agent.rs`

```rust
/// 子 Agent 类型
#[derive(Debug, Clone)]
pub enum SubAgentType {
    GeneralPurpose,  // 全部工具
    Explore,         // 只读工具
    Plan,            // 不含 Edit/Write
}

impl SubAgentType {
    /// 可用的工具名称列表（空 = 全部）
    pub fn allowed_tools(&self) -> &'static [&'static str] {
        match self {
            SubAgentType::GeneralPurpose => &[],
            SubAgentType::Explore => &[
                "read_file", "grep", "glob", "list_dir",
                "web_search", "web_fetch",
            ],
            SubAgentType::Plan => &[
                "read_file", "grep", "glob", "list_dir",
                "web_search", "web_fetch", "bash",
                "manage_todo_list",
            ],
        }
    }

    pub fn system_prompt_suffix(&self) -> &'static str {
        match self {
            SubAgentType::GeneralPurpose => SUBAGENT_GENERAL_PROMPT,
            SubAgentType::Explore => SUBAGENT_EXPLORE_PROMPT,
            SubAgentType::Plan => SUBAGENT_PLAN_PROMPT,
        }
    }
}

pub struct SubAgentResult {
    pub output: String,
    pub is_error: bool,
    pub tool_calls: u32,
    pub elapsed_ms: u64,
}

const SUBAGENT_GENERAL_PROMPT: &str = r#"
## 子 Agent 模式
你是主 Agent 派来的子 Agent，负责执行特定任务。
- 只做任务描述中要求的工作，不要多做
- 完成后直接返回结果，不需要向用户确认
- 你无法看到主对话上下文，所有必要信息已在任务描述中
- 不要使用 Agent 工具（禁止递归创建子 Agent）
"#;

const SUBAGENT_EXPLORE_PROMPT: &str = r#"
## 探索 Agent 模式
你是代码探索 Agent，负责搜索和定位代码。
- 只有只读工具（read_file, grep, glob, list_dir, web_search, web_fetch）
- 不能修改文件或执行 shell 命令
- 返回简洁报告：文件路径、行号、关键代码片段
- 直接搜索并报告，不需要确认
"#;

const SUBAGENT_PLAN_PROMPT: &str = r#"
## 规划 Agent 模式
你是软件架构 Agent，负责设计方案。
- 可以读取代码、搜索、执行只读 bash 命令
- 不能编辑或写入文件
- 输出结构化实现计划（步骤、涉及文件、潜在风险）
"#;
```

### Step 3: AgentTool 工具定义

**文件**：`crates/oa-core/src/tools/agent.rs`

```rust
use async_trait::async_trait;
use serde_json::{json, Value};
use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct AgentTool;

#[async_trait]
impl Tool for AgentTool {
    fn name(&self) -> &'static str { "agent" }

    fn description(&self) -> &'static str {
        "启动子 Agent 处理复杂多步骤任务。\
         \n何时使用：需要广泛搜索代码库（3+ 次搜索）、多步骤实现、设计方案。\
         \n多个独立任务可并行调用多个 Agent。\
         \n参数：description（3-5 词）、prompt（自包含任务描述，子 Agent 看不到主对话）、\
         subagent_type（general-purpose/explore/plan）、\
         run_in_background（后台运行，默认 false）"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "description": {"type": "string", "description": "3-5 词简短描述"},
                "prompt": {"type": "string", "description": "自包含任务描述"},
                "subagent_type": {
                    "type": "string",
                    "enum": ["general-purpose", "explore", "plan"]
                },
                "run_in_background": {
                    "type": "boolean",
                    "description": "后台运行（默认 false）"
                }
            },
            "required": ["description", "prompt", "subagent_type"]
        })
    }

    fn is_read_only(&self) -> bool { false }

    async fn call(&self, _ctx: ToolContext, _args: Value) -> ToolOutput {
        // 实际执行在引擎层拦截，这里不应被直接调用
        ToolOutput::error("Agent 工具由引擎内部处理")
    }
}
```

**注册**：在 `registry.rs` 的 `with_all_tools()` 和 `with_basic_tools()` 中加上 `.register(AgentTool)`。

### Step 4: AgentEvent 新增 variant

**文件**：`crates/oa-core/src/agent/engine.rs`

在 `AgentEvent` 枚举中新增（与其他 variant 同级）：

```rust
/// 子 Agent 已启动
SubAgentStarted {
    id: &'a str,
    description: &'a str,
    agent_type: &'a str,
},
/// 子 Agent 已完成
SubAgentCompleted {
    id: &'a str,
    tool_calls: u32,
    elapsed_ms: u64,
},
```

### Step 5: 引擎层拦截 agent 工具

**文件**：`crates/oa-core/src/agent/engine.rs`

在 pre-approval loop 中（处理 `ask_user_question` 和 `plan_write` 的同一区域），新增 `agent` 拦截。

**关键点**：
- 引擎已有 `ask_user_question`、`plan_write` 的拦截模式，`agent` 照此办理
- 拦截位置：工具审批阶段，在正常工具执行之前
- 子 Agent 用 `NoOpEmitter`（事件不发送到前端，只有主 Agent 的事件才发送）
- 子 Agent 结果作为正常 ToolResult 返回给 LLM

**伪代码**（放在 `plan_write` 拦截之后）：

```rust
// agent 工具 — 创建子 Agent 并运行
if tool_name == "agent" {
    let description = args.get("description").and_then(|v| v.as_str()).unwrap_or("");
    let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
    let agent_type_str = args.get("subagent_type").and_then(|v| v.as_str()).unwrap_or("general-purpose");
    let _background = args.get("run_in_background").and_then(|v| v.as_bool()).unwrap_or(false);

    let sub_type = match agent_type_str {
        "explore" => SubAgentType::Explore,
        "plan" => SubAgentType::Plan,
        _ => SubAgentType::GeneralPurpose,
    };

    self.emit(AgentEvent::SubAgentStarted { id: &tool_call_id, description, agent_type: agent_type_str });

    let result = self.run_sub_agent(sub_type, description, prompt, &tool_call_id).await;

    self.emit(AgentEvent::SubAgentCompleted {
        id: &tool_call_id,
        tool_calls: result.tool_calls,
        elapsed_ms: result.elapsed_ms,
    });

    tool_results.push(ExecutedToolResult {
        id: tool_call_id.clone(),
        name: "agent".to_string(),
        content: result.output,
        is_error: result.is_error,
        duration_ms: result.elapsed_ms,
    });

    continue;
}
```

### Step 6: run_sub_agent() 方法

**文件**：`crates/oa-core/src/agent/engine.rs`（impl AgentEngine 块内，新增方法）

```rust
async fn run_sub_agent(
    &self,
    agent_type: SubAgentType,
    description: &str,
    prompt: &str,
    parent_tool_id: &str,
) -> SubAgentResult {
    let start = Instant::now();

    // 1. 构建子 Agent 的 system prompt（基础 prompt + 类型后缀 + 任务描述）
    let system_prompt = format!(
        "{}\n\n{}\n\n## 当前任务\n{}",
        self.agent_config.system_prompt,
        agent_type.system_prompt_suffix(),
        prompt,
    );

    // 2. 限制工具集
    let allowed = agent_type.allowed_tools();
    let tool_defs: Vec<ToolDef> = if allowed.is_empty() {
        self.tool_registry.all_definitions()
    } else {
        self.tool_registry
            .filter(allowed)
            .all_definitions()
    };

    // 3. 子 Agent 配置（限制轮次）
    let mut sub_config = self.agent_config.clone();
    sub_config.system_prompt = system_prompt;
    sub_config.max_tool_rounds = self.agent_config.max_tool_rounds.min(15);
    sub_config.permission_mode = PermissionMode::Auto; // 子 Agent 不弹审批

    // 4. 创建子引擎
    let mut sub_engine = AgentEngine {
        conversation_id: Uuid::new_v4(),
        llm_client: Arc::clone(&self.llm_client),
        tool_registry: Arc::clone(&self.tool_registry),
        agent_config: sub_config,
        context_config: self.context_config.clone(),
        state: AgentState::Idle,
        history: Vec::new(),
        cancellation_token: self.cancellation_token.clone(),
        token_counter: TokenCounter::default(),
        workspace_root: self.workspace_root.clone(),
        pending_approval: Arc::new(Mutex::new(None)),
        pending_question: Arc::new(Mutex::new(None)),
        pending_plan_review: Arc::new(Mutex::new(None)),
        context_files: Arc::new(RwLock::new(Vec::new())),
    };

    // 5. 用过滤后的工具定义运行
    let run_result = sub_engine
        .run_with_tools(prompt.to_string(), &tool_defs, &NoOpEmitter)
        .await;

    let elapsed_ms = start.elapsed().as_millis() as u64;

    match run_result {
        Ok(summary) => SubAgentResult {
            output: summary.final_message,
            is_error: false,
            tool_calls: summary.tool_calls_count,
            elapsed_ms,
        },
        Err(e) => SubAgentResult {
            output: format!("子 Agent 执行失败：{e}"),
            is_error: true,
            tool_calls: 0,
            elapsed_ms,
        },
    }
}
```

**注意**：`run_with_tools()` 是 `run()` 的变体，接受外部传入的 `&[ToolDef]` 而不是从 `tool_registry.all_definitions()` 获取。如果不想新增方法，可以在 `run()` 内部判断：当传入 `Vec<ToolDef>` 时使用它们，否则从 registry 获取。最简单的做法是给 `run()` 加一个 `override_tools: Option<&[ToolDef]>` 参数。

### Step 7: Tauri 事件映射

**文件**：`crates/oa-tauri/src/state.rs` — `TauriEventEmitter::emit()` 的 match 块新增：

```rust
AgentEvent::SubAgentStarted { id, description, agent_type } => (
    "agent:sub-agent-started",
    serde_json::json!({ "id": id, "description": description, "agentType": agent_type }),
),
AgentEvent::SubAgentCompleted { id, tool_calls, elapsed_ms } => (
    "agent:sub-agent-completed",
    serde_json::json!({ "id": id, "toolCalls": tool_calls, "elapsedMs": elapsed_ms }),
),
```

**文件**：`crates/oa-tauri/src/events.rs` 新增常量（可选，也可以直接在 match 中用字符串字面量）。

### Step 8: 系统提示词更新

**文件**：`crates/oa-core/src/prompts/system.md`

在工具使用部分新增：

```markdown
## Agent 工具（子 Agent 调度）

使用 `agent` 工具启动子 Agent 处理复杂任务：

- **explore**: 需要 3+ 次搜索/读取时使用，只有只读工具，保护主对话上下文
- **general-purpose**: 多步骤复杂实现任务
- **plan**: 设计方案，不写代码
- 多个独立任务可并行调用多个 Agent（在同一条消息中）

关键规则：
- 子 Agent 看不到主对话，prompt 必须自包含所有必要信息
- 子 Agent 结果直接返回，不需要二次确认
- 简单任务不要用 Agent（1-2 次搜索直接自己做）
```

### Step 9: 模块注册

**`crates/oa-core/src/agent/mod.rs`**：
```rust
pub mod sub_agent;
```

**`crates/oa-core/src/tools/mod.rs`**：
```rust
pub mod agent;
```

---

## 实施顺序（建议 commit 顺序）

1. **ToolRegistry: Box → Arc + filter()** — 纯重构，不影响功能
2. **SubAgentType + 提示词** — 创建 `sub_agent.rs`
3. **AgentTool 工具定义** — 创建 `agent.rs`，注册
4. **AgentEvent + Tauri 事件** — 新增 variant 和映射
5. **引擎层拦截 + run_sub_agent()** — 核心逻辑
6. **系统提示词更新** — system.md
7. **前端子 Agent 卡片**（可选）— 展示子 Agent 状态

---

## 验证

1. 发送「帮我在代码库中搜索所有认证相关的代码」→ 模型调用 explore Agent → 搜索结果返回 → 主 Agent 总结
2. 发送「同时检查前端和后端的类型错误」→ 模型并行调用 2 个 Agent
3. Plan 模式下 → 模型用 plan Agent 设计方案，不修改文件
4. 取消主 Agent → 子 Agent 也取消（共享 CancellationToken）
