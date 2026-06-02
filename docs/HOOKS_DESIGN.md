# Hooks 系统设计

参考 Claude Code 的 hooks 系统，为 Open-Agent 实现事件驱动的自动化能力。

---

## 什么是 Hooks

Hooks 是在 Agent 生命周期的特定节点自动触发用户自定义逻辑。类似 Git hooks 或 CI/CD pipeline——在关键时刻自动跑脚本、调 LLM、发 HTTP 请求。

### 典型场景

- **安全检查**：模型要执行 `bash` → PreToolUse hook 检查命令，拒绝 `rm -rf /`
- **自动审批**：PostToolUse hook 让 LLM 审查工具执行结果，决定是否继续
- **通知**：Agent 完成一轮对话 → Notification hook 发 Slack/飞书消息
- **上下文注入**：UserPromptSubmit hook 自动附上当前 git branch、CI 状态

---

## Claude Code 的 Hooks（参考）

### 架构

```
用户操作 / Agent 生命周期事件
  ↓
HookDispatcher（事件分发器）
  ↓ 匹配注册的 hook
执行 hook（command | prompt | http | agent）
  ↓ 收集结果
继续或阻断原有流程
```

### 事件类型（27 种）

| 分类 | 事件 | 触发时机 |
|------|------|---------|
| **工具** | `PreToolUse` | 模型要调用工具，可拦截修改参数或拒绝 |
| | `PostToolUse` | 工具执行完成，可审查结果 |
| | `PostToolUseFailure` | 工具执行失败 |
| **会话** | `SessionStart` / `SessionEnd` | 会话开始/结束 |
| | `UserPromptSubmit` | 用户发送消息 |
| **通知** | `Notification` | Agent 需要通知用户（如后台任务完成） |
| | `PermissionRequest` | 请求用户授权 |
| **压缩** | `PreCompact` / `PostCompact` | 上下文压缩前后 |
| **子 Agent** | `SubagentStart` / `SubagentStop` | 子 Agent 启动/完成 |
| **其他** | `Stop` | Agent 停止运行 |
| | `PreChatCompaction` | 对话历史压缩前 |

### Hook 类型（4 种）

| 类型 | 执行方式 | 用途 |
|------|---------|------|
| **command** | 执行 shell 命令 | 安全检查、文件操作、发通知 |
| **prompt** | 调 LLM 处理 | 智能判断（如「这个工具调用是否安全」） |
| **http** | 发 HTTP 请求 | webhook 通知、调外部 API |
| **agent** | 启动子 Agent | 复杂审查任务（如代码审查 Agent） |

### 配置格式

```json
// settings.json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "bash",
        "type": "command",
        "command": "echo 'bash hook triggered'",
        "timeout": 5000
      }
    ],
    "PostToolUse": [
      {
        "matcher": "write_file|edit_file",
        "type": "prompt",
        "prompt": "审查以下文件改动是否有安全问题：$TOOL_RESULT",
        "timeout": 15000
      }
    ],
    "UserPromptSubmit": [
      {
        "type": "http",
        "url": "https://hooks.slack.com/...",
        "method": "POST",
        "body": {"text": "用户发了一条消息"}
      }
    ]
  }
}
```

---

## Open-Agent 实现方案

### 第一阶段：5 个核心事件 + 2 种 Hook 类型

先做最实用的子集，后续逐步扩展。

**事件**：`PreToolUse`、`PostToolUse`、`UserPromptSubmit`、`SessionStart`、`Notification`

**Hook 类型**：`command`、`prompt`

HTTP 和 agent 类型留到第二阶段。

### 新增文件

#### 1. `crates/oa-core/src/hooks/mod.rs`

模块入口。

#### 2. `crates/oa-core/src/hooks/types.rs`

```rust
/// Hook 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookDefinition {
    /// 匹配规则（正则），匹配 tool_name 或事件相关字段。不填 = 匹配所有
    #[serde(default)]
    pub matcher: Option<String>,
    /// Hook 类型
    pub hook_type: HookType,
    /// 超时（毫秒），默认 5000
    #[serde(default = "default_timeout")]
    pub timeout_ms: u64,
    /// command 类型：shell 命令
    #[serde(default)]
    pub command: Option<String>,
    /// prompt 类型：给 LLM 的 prompt
    #[serde(default)]
    pub prompt: Option<String>,
}

fn default_timeout() -> u64 { 5000 }

/// 两种 Hook 类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookType {
    Command,
    Prompt,
    // 第二阶段：Http, Agent
}

/// Hook 事件
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HookEvent {
    PreToolUse,
    PostToolUse,
    UserPromptSubmit,
    SessionStart,
    Notification,
}

/// Hook 执行上下文（传递给 hook 的环境变量和元数据）
#[derive(Debug, Clone)]
pub struct HookContext {
    /// 触发事件
    pub event: HookEvent,
    /// 工具名（PreToolUse / PostToolUse 时）
    pub tool_name: Option<String>,
    /// 工具参数 JSON（PreToolUse / PostToolUse 时）
    pub tool_args: Option<serde_json::Value>,
    /// 工具结果（PostToolUse 时）
    pub tool_result: Option<String>,
    /// 用户输入（UserPromptSubmit 时）
    pub user_message: Option<String>,
    /// 工作空间路径
    pub workspace_root: Option<std::path::PathBuf>,
}

/// Hook 执行结果
#[derive(Debug, Clone)]
pub enum HookOutcome {
    /// 继续正常流程
    Continue,
    /// 阻断当前操作（PreToolUse 拒绝、UserPromptSubmit 拦截）
    Block { reason: String },
    /// 阻断并替换为指定文本
    Override { message: String },
}
```

#### 3. `crates/oa-core/src/hooks/dispatcher.rs`

```rust
/// Hook 分发器 — 管理已注册的 hooks 并在事件发生时执行
pub struct HookDispatcher {
    hooks: HashMap<HookEvent, Vec<HookDefinition>>,
}

impl HookDispatcher {
    /// 从配置加载 hooks
    pub fn from_config(config: &HooksConfig) -> Self { ... }

    /// 分发事件，执行所有匹配的 hooks（按注册顺序）
    pub async fn dispatch(
        &self,
        event: HookEvent,
        ctx: &HookContext,
        llm_client: Option<&Arc<LlmClient>>,  // prompt 类型需要
        emitter: &dyn EventEmitter,
    ) -> Vec<HookOutcome> {
        let hooks = self.hooks.get(&event).cloned().unwrap_or_default();
        let mut outcomes = Vec::new();

        for hook in hooks {
            // 检查 matcher
            if !self.matches(&hook, ctx) {
                continue;
            }

            let result = match hook.hook_type {
                HookType::Command => execute_command_hook(&hook, ctx).await,
                HookType::Prompt => execute_prompt_hook(&hook, ctx, llm_client).await,
            };

            outcomes.push(result);
        }
        outcomes
    }

    /// 检查 matcher 是否匹配当前上下文
    fn matches(&self, hook: &HookDefinition, ctx: &HookContext) -> bool {
        match &hook.matcher {
            None => true,
            Some(pattern) => {
                let target = match ctx.event {
                    HookEvent::PreToolUse | HookEvent::PostToolUse =>
                        ctx.tool_name.as_deref().unwrap_or(""),
                    _ => "",
                };
                // 简化版：直接字符串包含匹配，后续可换 regex
                target.contains(pattern.as_str())
            }
        }
    }
}
```

#### 4. `crates/oa-core/src/hooks/executors.rs`

```rust
/// 执行 command 类型 hook
async fn execute_command_hook(
    hook: &HookDefinition,
    ctx: &HookContext,
) -> HookOutcome {
    let cmd = match &hook.command {
        Some(c) => substitute_env_vars(c, ctx),
        None => return HookOutcome::Continue,
    };

    let output = tokio::process::Command::new("sh")
        .arg("-c")
        .arg(&cmd)
        .env("OA_EVENT", ctx.event_name())
        .env("OA_TOOL_NAME", ctx.tool_name.as_deref().unwrap_or(""))
        .env("OA_TOOL_ARGS", &ctx.tool_args_json())
        .env("OA_TOOL_RESULT", ctx.tool_result.as_deref().unwrap_or(""))
        .env("OA_WORKSPACE", ctx.workspace_root_str())
        .output()
        .await;

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if stdout.is_empty() {
                HookOutcome::Continue
            } else {
                // 非空 stdout → 作为额外上下文
                HookOutcome::Override { message: stdout }
            }
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            HookOutcome::Block {
                reason: format!("Hook 执行失败（exit {}）：{}", out.status, stderr.trim()),
            }
        }
        Err(e) => {
            tracing::warn!("Hook 执行异常：{e}");
            HookOutcome::Continue  // 异常不阻断
        }
    }
}

/// 执行 prompt 类型 hook
async fn execute_prompt_hook(
    hook: &HookDefinition,
    ctx: &HookContext,
    llm_client: Option<&Arc<LlmClient>>,
) -> HookOutcome {
    let client = match llm_client {
        Some(c) => c,
        None => return HookOutcome::Continue,
    };

    let prompt = match &hook.prompt {
        Some(p) => substitute_env_vars(p, ctx),
        None => return HookOutcome::Continue,
    };

    let messages = vec![
        ChatMessage::system("你是 Hook 执行器。快速判断并返回结果。"),
        ChatMessage::user(&prompt),
    ];

    match client.chat(&messages, None, Some(256), Some(0.1)).await {
        Ok(response) => {
            let text = response.choices.first()
                .and_then(|c| c.message.content.as_deref())
                .unwrap_or("");
            if text.to_lowercase().contains("block") {
                HookOutcome::Block { reason: text.to_string() }
            } else {
                HookOutcome::Continue
            }
        }
        Err(e) => {
            tracing::warn!("Prompt hook 执行异常：{e}");
            HookOutcome::Continue
        }
    }
}
```

### 修改文件

#### 5. `crates/oa-core/src/config/settings.rs` — 新增 HooksConfig

```rust
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HooksConfig {
    #[serde(default)]
    pub PreToolUse: Vec<HookDefinition>,
    #[serde(default)]
    pub PostToolUse: Vec<HookDefinition>,
    #[serde(default)]
    pub UserPromptSubmit: Vec<HookDefinition>,
    #[serde(default)]
    pub SessionStart: Vec<HookDefinition>,
    #[serde(default)]
    pub Notification: Vec<HookDefinition>,
}
```

挂载到 `AppConfig`：

```rust
pub struct AppConfig {
    // ... 已有字段
    #[serde(default)]
    pub hooks: HooksConfig,
}
```

#### 6. `crates/oa-tauri/src/state.rs` — AppState 新增 HookDispatcher

```rust
pub struct AppState {
    // ... 已有字段
    pub hook_dispatcher: Arc<HookDispatcher>,
}
```

#### 7. `crates/oa-core/src/agent/engine.rs` — 事件点触发 hooks

在关键位置插入 `dispatch_hooks()` 调用：

**PreToolUse** — `run_with_tools` pre-approval loop 中，工具执行前：

```rust
let hook_ctx = HookContext {
    event: HookEvent::PreToolUse,
    tool_name: Some(call.function.name.clone()),
    tool_args: Some(args.clone()),
    ...
};
let outcomes = self.dispatch_hooks(HookEvent::PreToolUse, &hook_ctx).await;
for outcome in outcomes {
    if let HookOutcome::Block { reason } = outcome {
        self.history.push(ChatMessage::tool(call.id.clone(), reason, true));
        continue; // 跳过该工具
    }
}
```

**PostToolUse** — 工具执行完成后、结果推入 history 前

**UserPromptSubmit** — `send_message` 中，用户消息追加后、引擎启动前

**SessionStart** — `AgentEngine::new` 时

**Notification** — 当需要通知用户时（如后台子 Agent 完成）

### Hook 环境变量

`command` 类型 hook 通过环境变量获取上下文：

| 变量 | 含义 |
|------|------|
| `OA_EVENT` | 事件名：`PreToolUse` / `PostToolUse` 等 |
| `OA_TOOL_NAME` | 工具名（PreToolUse / PostToolUse 时） |
| `OA_TOOL_ARGS` | 工具参数 JSON |
| `OA_TOOL_RESULT` | 工具执行结果文本（PostToolUse 时） |
| `OA_USER_MESSAGE` | 用户输入（UserPromptSubmit 时） |
| `OA_WORKSPACE` | 工作空间路径 |

`prompt` 类型 hook 的 prompt 文本中可以用 `$OA_TOOL_NAME` 等占位符，执行前替换。

---

## 实施步骤（5 个 commit）

### Commit 1: Hook 类型定义
- `crates/oa-core/src/hooks/mod.rs`
- `crates/oa-core/src/hooks/types.rs` — HookEvent, HookType, HookDefinition, HookContext, HookOutcome
- `HooksConfig` 挂载到 `AppConfig`

### Commit 2: Hook 分发器
- `crates/oa-core/src/hooks/dispatcher.rs` — HookDispatcher, 加载/匹配/分发
- `AppState` 新增 `hook_dispatcher`

### Commit 3: Command + Prompt 执行器
- `crates/oa-core/src/hooks/executors.rs` — shell 命令执行、LLM prompt 调用
- 环境变量注入、超时处理

### Commit 4: Engine 事件点接入
- `PreToolUse` / `PostToolUse` — pre-approval loop
- `UserPromptSubmit` — send_message
- `SessionStart` — AgentEngine 构造
- `Notification` — 通知场景

### Commit 5: 端到端验证
- 写一个测试 hook：PreToolUse 匹配 `bash`，打印命令到日志
- 发送消息 → 观察 hook 是否触发

---

## 验证

1. 在 settings 中配置 PreToolUse hook（command 类型，匹配 `bash`）
2. 发送消息「运行 ls」→ 模型调用 bash → hook 触发 → 日志可见
3. 配置 PostToolUse hook（prompt 类型，匹配 `write_file`）→ 模型写文件后触发审查
4. Hook 返回 Block → 工具调用被拒绝，模型看到拒绝原因
