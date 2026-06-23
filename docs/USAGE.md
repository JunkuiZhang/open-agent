# Open-Agent 使用指南

## 目录

- [多 Agent 系统](#多-agent-系统)
- [Skills 系统](#skills-系统)
- [MCP 集成](#mcp-集成)
- [Hooks 系统](#hooks-系统)

---

## 多 Agent 系统

Open-Agent 当前以 DeepSeek 为唯一重点模型族。设置页允许维护多个模型配置，但这些配置应视为 DeepSeek / DeepSeek-compatible endpoint，而不是多 provider 管理中心。

主 Agent 可通过 `agent` 工具启动子 Agent 处理复杂任务。子 Agent 运行在受限工具集和独立上下文中，结果返回主 Agent 继续处理。

### 子 Agent 类型

| 类型 | 可用工具 | 场景 |
|------|---------|------|
| `explore` | read_file, grep, glob, list_dir, web_search, web_fetch | 3+ 次搜索/读取 |
| `plan` | explore + bash + manage_todo_list | 设计方案，不写代码 |
| `general-purpose` | 全部工具（不含 agent） | 多步骤复杂实现 |

### 使用方式

```
# 模型自动调用（看到复杂任务时）
用户：帮我找出所有使用 deprecated API 的地方，然后生成迁移方案

# 模型可能调用 agent 工具：
# 1. agent(explore, "搜索 deprecated API 调用")
# 2. agent(plan, "基于搜索结果设计方案")
```

**配置（AgentConfig）：**

```json
{
  "agent": {
    "max_tool_rounds": 25        // 主 Agent 最大工具轮次
  }
}
```

子 Agent 自动限制 `max_tool_rounds = min(主配置, 15)`。

### 并行执行

同一条消息中的多个 agent 调用会并行运行。

### 后台执行

模型可以传 `run_in_background: true`，子 Agent 通过 `tokio::spawn` 脱离主循环独立运行，主 Agent 立即得到占位结果继续下一轮。

---

## Skills 系统

Skill 是 `YAML frontmatter + Markdown body` 格式的工作流定义文件。用户可创建自己的 skill，也可覆盖内置 skill。

### 文件格式

```markdown
---
name: my-review
description: 专注于安全审查的代码 review
allowed-tools: bash, read_file, grep, glob
---

你是一个安全审查专家。审查当前改动：

1. 检查是否有 SQL 注入、XSS、路径遍历
2. 检查是否有硬编码密钥
3. 输出逐文件报告
```

### 字段说明

| 字段 | 必填 | 说明 |
|------|------|------|
| `name` | ✅ | kebab-case 唯一标识 |
| `description` | ✅ | 一句话，LLM 靠它匹配意图 |
| `allowed-tools` | ❌ | 逗号分隔的工具白名单，不填 = 全部 |
| `model` | ❌ | 预留字段，当前运行时不覆盖主模型 |
| `hidden` | ❌ | true = `/help` 不显示，只能隐式触发 |

### 存放位置（优先级从低到高）

```
内置（编译进二进制）
  ↓ 可覆盖
~/.open-agent/skills/          # 用户级，所有项目可用
  ↓ 可覆盖
{project}/.open-agent/skills/   # 项目级，团队共享
```

### 调用方式

```
# 显式调用
/commit              → 直接激活 commit skill，注入 body

# 隐式调用（模型主动）
用户：帮我提交代码   → 模型看到 skill 列表 → 调用 skill(name="commit") → body 注入
用户：review 一下    → 模型调用 skill(name="review") → 按 body 步骤执行
```

**`/help`** 列出所有可用 skill。

### 内置 Skills

| Skill | 描述 |
|-------|------|
| `commit` | 生成 conventional commits 格式的 commit message 并提交 |
| `review` | 审查当前分支改动，输出结构化报告 |

---

## 桌面工作台

左侧包含三个主要视图：

| 视图 | 用途 |
|---|---|
| `Tasks` | 展示 `manage_todo_list` 维护的任务，并标记最近一次 todo 工具更新 |
| `Activity` | 展示本会话工具调用时间线、耗时、结果和审批历史 |
| `History` | 对话列表、新建、切换、删除和重命名 |

底部状态栏展示 Agent 状态、权限模式、工作区、上下文 token。点击模型名可查看：

- token usage 和上下文窗口占比
- system/tools/messages token 分解
- 工具成功/失败数
- 压缩次数
- 当前上下文文件列表

---

## 质量检查

```bash
bun run verify
```

`verify` 会运行前端构建、Rust workspace 测试和 Tauri crate 检查。

离线 DeepSeek mock server 测试默认被忽略，因为某些沙箱环境不允许绑定 loopback TCP。可在允许本地 TCP 的环境单独运行：

```bash
cargo test -p oa-core mock_deepseek -- --ignored
```

---

## MCP 集成

通过 stdio transport 连接外部 MCP server（如数据库工具、API 网关），以 `mcp__{server}__{tool}` 格式暴露给 LLM。

### 快速开始

1. **安装 MCP server**（以 sqlite 为例）：

```bash
pip install mcp-server-sqlite
```

2. **创建配置文件** `.mcp.json`（项目根）：

```json
{
  "mcpServers": {
    "sqlite": {
      "command": "uvx",
      "args": ["mcp-server-sqlite", "--db-path", "data.db"],
      "permission": "ask"
    }
  }
}
```

3. **打开项目** → 自动连接 MCP server → 工具注入 LLM 上下文

4. **使用**：

```
用户：列出数据库中所有表
→ 模型看到工具 mcp__sqlite__list_tables
→ 调用 → 返回结果
```

### 配置

```json
{
  "mcpServers": {
    "server-name": {
      // stdio transport
      "command": "uvx",
      "args": ["mcp-server-xxx", "--flag", "value"],
      "env": { "API_KEY": "xxx" },

      // 权限（默认 ask）
      "permission": "allow"   // allow | ask | deny
    }
  }
}
```

### 权限

| 级别 | 行为 |
|------|------|
| `allow` | 自动执行，无需确认 |
| `ask` | 每次弹审批对话框 |
| `deny` | 禁止使用，不建立连接 |

### 配置文件加载

```
~/.open-agent/mcp.json    → 用户级
{project}/.mcp.json        → 项目级（覆盖同名 server）
```

### 架构决策

- MCP 工具以 `mcp__` 前缀标识，引擎层拦截路由
- workspace 切换时 `tokio::spawn` 后台异步初始化，不阻塞 UI
- 子 Agent 不继承 MCP 工具（`mcp_manager: None`）

---

## Hooks 系统

在 Agent 生命周期关键节点自动触发自定义逻辑。

### 事件类型

| 事件 | 触发时机 | 可阻断 |
|------|---------|--------|
| `PreToolUse` | 工具执行前 | ✅ |
| `PostToolUse` | 工具执行后 | ❌ |
| `SessionStart` | 会话开始时 | ❌ |

### Hook 类型

**command** — 执行 shell 命令，通过环境变量获取上下文：

| 环境变量 | 含义 |
|---------|------|
| `OA_EVENT` | 事件名 |
| `OA_TOOL_NAME` | 工具名 |
| `OA_TOOL_ARGS` | 工具参数 JSON |
| `OA_TOOL_RESULT` | 工具结果（PostToolUse） |
| `OA_WORKSPACE` | 工作空间路径 |

**prompt** — 调 LLM 分析，返回含 `BLOCK` 则阻断：

占位符（执行前自动替换）：
`$OA_TOOL_NAME` `$OA_TOOL_ARGS` `$OA_TOOL_RESULT` `$OA_WORKSPACE`

### 配置（settings.json）

```json
{
  "hooks": {
    "SessionStart": [
      {
        "type": "command",
        "command": "echo '新会话开始 → 工作空间：$OA_WORKSPACE'",
        "timeout": 3000
      }
    ],
    "PreToolUse": [
      {
        "matcher": "bash",
        "type": "prompt",
        "prompt": "检查这个命令是否安全，可能破坏文件的回复 BLOCK：\n$OA_TOOL_ARGS",
        "timeout": 10000
      },
      {
        "matcher": "",
        "type": "command",
        "command": "echo '工具即将执行：$OA_TOOL_NAME' >> /tmp/oa-tool-log.txt"
      }
    ],
    "PostToolUse": [
      {
        "matcher": "write_file|edit_file",
        "type": "prompt",
        "prompt": "审查以下文件改动是否有安全问题，有则回复 BLOCK：\n$OA_TOOL_RESULT",
        "timeout": 15000
      }
    ]
  }
}
```

### 行为规则

- **Block** — PreToolUse 返回 Block 拒绝工具，模型看到拒绝原因
- **超时** — 超时不阻断，`warn!` 日志记录
- **matcher 为空** — 匹配所有工具
- **异常** — 任何执行异常都返回 `Continue`，不阻断正常流程
- **Block 终止** — 第一个 Block 返回后，该事件的后续 hook 不再执行

---

## 附录：各系统启动时的加载顺序

```
应用启动
  ├─ AppConfig 加载（含 hooks 配置）
  │    └─ HookDispatcher 初始化
  ├─ Skills 加载（用户 ~/.open-agent/skills/ 暂无 workspace）
  └─ MCP 未加载（需 workspace）

打开项目
  ├─ Skills 重载（用户级 + 项目级覆盖）
  ├─ MCP 异步加载（.mcp.json → spawn 子进程 → initialize 握手）
  └─ workspace:changed 事件

发送消息
  ├─ Skill 列表注入 system prompt
  ├─ Skills 映射注入 AgentConfig.skills
  ├─ MCP 工具注入 LLM tool list（mcp__ 前缀）
  ├─ SessionStart hook 触发
  ├─ Agent 循环
  │    ├─ 工具调用 → PreToolUse hook → 执行 → PostToolUse hook
  │    ├─ skill tool → 引擎拦截，注入 body
  │    ├─ agent tool → 子引擎，NoOpEmitter，并行/后台
  │    └─ mcp__* tool → MCP manager 路由，权限检查
  └─ 结果返回
```
