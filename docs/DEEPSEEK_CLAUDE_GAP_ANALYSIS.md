# DeepSeek-only 定位下的 Claude / cc-haha 差异分析

本文比较当前 Open-Agent 与 `cc-haha` 中 Claude Code 风格实现的主要差异，并给出在 **只专注 DeepSeek** 前提下更适合本项目的提升方向。

## 定位结论

Open-Agent 不应该按 `cc-haha` 的完整产品面逐项追赶。

`cc-haha` 的目标更接近 Claude Code 全量工作台：CLI、桌面端、本地 server、远程 H5、IM 接入、多 provider、插件市场、任务系统、Computer Use 等都在同一产品里展开。Open-Agent 当前更适合作为一个 **DeepSeek-first / DeepSeek-only 的桌面编程 Agent**：后端用 Rust 实现可控的 agent loop，前端提供清晰的桌面交互，重点把 DeepSeek 模型在代码仓库里的实际可用性做好。

因此，本项目的优先级不是“复制 Claude Code 的所有生态功能”，而是：

1. 让 DeepSeek 工具调用稳定、可观测、可恢复。
2. 让文件编辑、Shell、Git 操作足够安全。
3. 让桌面端清楚展示上下文、代码改动、权限审批和执行过程。
4. 建立足够的测试与质量门禁，保证 agent 行为不会随改动退化。

## 架构差异

| 维度 | Open-Agent | cc-haha |
|---|---|---|
| 核心语言 | Rust `oa-core` + Tauri bridge + React | TypeScript/Bun runtime + Ink CLI + Tauri desktop |
| 模型定位 | DeepSeek / OpenAI-compatible 接口为核心 | Claude Code 运行时扩展，多 provider 与远程生态 |
| Agent loop | `crates/oa-core/src/agent/engine.rs` 原生实现 | Claude Code 风格 query/runtime，围绕 TS 工具生态扩展 |
| 工具系统 | 文件、搜索、Shell、Web、Plan、Todo、Sub-agent、Skill、MCP 雏形 | Bash/PowerShell、LSP、Notebook、Worktree、Browser、Cron、Team、Task、MCP resource 等 |
| 桌面端 | 聊天、对话列表、设置、状态栏、基础工具展示 | 多项目、多 tab、右侧改动、Diff、Worktree、权限中心、远程入口 |
| 安全策略 | 有审批通道和工具元数据，Shell 校验较基础 | 命令语义解析、权限规则、危险命令提示、sandbox、路径约束更完整 |
| 测试体系 | 当前脚本较少，主要依赖 Rust/前端基础检查 | 大量 unit/server/desktop/e2e/quality gate/provider smoke |

Open-Agent 的优势是核心边界更清晰：`oa-core` 不依赖 Tauri，后续可以更容易做 CLI、测试、服务化或嵌入式运行。`cc-haha` 的优势是产品化经验丰富，尤其是工具安全、桌面工作流和质量门禁。

## 已经具备的基础

当前项目已经不是早期的“聊天 + 7 个工具”形态，代码里已经出现了不少 Claude Code 类似设计：

- `agent/engine.rs`：思考-行动-观察循环、事件流、审批、子 Agent、上下文压缩。
- `tools/registry.rs`：统一工具注册表，包含文件、搜索、Shell、Web、Plan、Todo、Sub-agent、Skill 等工具。
- `prompts/builder.rs`：Prompt section 与动态边界，接近 `cc-haha` 的 prompt section 思路。
- `mcp/`、`hooks/`、`skills/`、`memory/`：已经有扩展能力雏形。
- `conversation/`：对话持久化、标题/摘要基础能力。
- `project/`：Git 状态和项目扫描能力。

这说明 Open-Agent 的下一步重点应是“加固和产品化”，而不是重做整体架构。

## 关键差距

### 1. Shell 安全模型不足

当前 `bash` 工具主要负责执行命令、超时、输出截断和进程组清理。这对可用性足够，但对真实代码仓库里的高风险操作不够。

`cc-haha` 的 Bash / PowerShell 实现包含更细的安全策略：

- 命令前缀权限规则，例如允许 `npm test`，但不等于允许任意 shell。
- 危险命令识别，例如 `rm -rf`、`git reset --hard`、`git clean -fd`、`git push --force`。
- Shell substitution、重定向、wrapper、sed 编辑等语义检查。
- read-only 模式、路径约束、sandbox 选择。
- 权限弹窗中展示更具体的风险说明。

DeepSeek-only 定位下，这部分仍然是最高优先级，因为模型是否是 DeepSeek 不改变 Shell 风险。

### 2. 文件编辑缺少强 Diff 体验

文件写入和编辑工具已经存在，但桌面端应把变更展示作为核心能力：

- 每次写文件/编辑文件前后生成 diff。
- 审批弹窗展示文件路径、增删行、摘要和完整 diff 入口。
- 右侧工作区面板展示当前所有未提交变更。
- 支持撤销最近一次 Agent 编辑。

这比引入更多外部生态更重要，因为 coding agent 的核心价值是修改代码，而用户需要看清楚它改了什么。

### 3. DeepSeek 适配还可以更专门

当前配置仍是通用 OpenAI-compatible 形态。既然项目只专注 DeepSeek，可以把模型层做得更直接：

- 默认模型、base URL、错误信息都按 DeepSeek 语义设计。
- 针对 DeepSeek tool calling 做 fixture 测试，锁定请求和响应格式。
- 对 DeepSeek 限流、余额不足、上下文超限、JSON/tool-call 格式异常给出可恢复错误。
- token 估算和上下文阈值按 DeepSeek 实际模型窗口配置。
- Prompt 明确适配 DeepSeek 在工具调用、计划、代码编辑上的行为偏好。

不建议近期引入 Anthropic、Ollama、Gemini 等 provider 抽象。多 provider 会拉高测试矩阵和配置复杂度，削弱 DeepSeek-only 产品的聚焦。

### 4. 桌面端仍偏基础聊天界面

当前前端已经有 `ChatView`、`MessageList`、`ChatInput`、`Sidebar`、`StatusBar`、`ApprovalDialog`、`QuestionDialog` 等基础组件，但与 `cc-haha` 的桌面工作台相比，缺少几个面向开发任务的核心视图：

- 工作区 Git 变更面板。
- 文件 Diff 查看器。
- 当前上下文文件列表和 token 占用。
- 工具调用时间线。
- 计划执行进度和任务树。
- 权限历史和最近批准规则。

DeepSeek-only 不影响这些需求。模型越固定，越应该把桌面端做成围绕 DeepSeek agent 执行过程的可观察工作台。

### 5. 测试和质量门禁不足

`cc-haha` 有大量按模块划分的检查脚本和测试。Open-Agent 当前根 `package.json` 只有基础前端脚本，缺少统一质量入口。

建议至少建立以下脚本：

```json
{
  "scripts": {
    "check:frontend": "tsc && vite build",
    "check:core": "cargo test -p oa-core",
    "check:tauri": "cargo check -p oa-tauri",
    "verify": "npm run check:frontend && cargo test"
  }
}
```

后续再补：

- DeepSeek API 请求/响应 fixture tests。
- Bash 权限和危险命令测试。
- 文件编辑 diff tests。
- 对话恢复和上下文压缩 tests。
- 前端组件 tests，覆盖审批、工具展示、Diff、设置面板。

## DeepSeek-only 路线下不建议优先做的事

以下能力在 `cc-haha` 中很重要，但不应成为 Open-Agent 近期重点：

- 多 provider 管理中心。
- OAuth / provider proxy / provider presets。
- Telegram、飞书、微信、钉钉等 IM 接入。
- H5 远程访问。
- 大型插件市场。
- Computer Use。
- Cron / team / remote task 平台化能力。

这些功能会显著增加系统面和测试成本。除非项目目标从 DeepSeek 桌面编程助手转向完整协作平台，否则应延后。

## 建议提升优先级

> 状态更新（2026-06-24）：P0、P2 和 P1 中未被暂缓的可观察性工作已落地。用户明确暂缓的 P1 项仍不纳入当前迭代：Git 变更面板、会话期间最近 Agent 改动/Diff 浏览。

### P0：安全与 DeepSeek 稳定性

1. Shell 风险提示：已增加危险命令识别、风险级别和审批弹窗说明；持久化命令前缀白名单仍可后续增强。
2. 文件写入和编辑审批：已有 dry-run diff 审批流程；更完整的 session-level Diff 浏览暂缓。
3. DeepSeek tool calling fixture tests：已覆盖普通回复、工具调用、工具错误、流式 reasoning/tool call、坏 JSON。
4. DeepSeek 错误分类：已覆盖认证失败、限流、余额不足、上下文超限、网络失败、响应格式异常，并避免不可恢复错误反复重试。
5. 统一质量脚本：已增加 `check:frontend`、`check:core`、`check:tauri`、`verify`。

### P1：开发工作台体验

1. Git 变更面板：暂缓。
2. session-level Diff/Plan 最近改动浏览：暂缓。
3. 上下文可视化：已在状态栏统计弹窗展示 token 分解、上下文文件、压缩和运行指标。
4. 工具调用时间线：已增加左侧 Activity 面板展示工具调用、结果、耗时和审批历史。
5. Plan / Todo 与实际工具调用关联：已在 Tasks 面板展示 `manage_todo_list` 最近更新时间和当前任务关联提示。

### P2：DeepSeek 专属优化

1. 已根据 DeepSeek 能力表调整默认 `context.window_size`、`max_tokens` 和压缩阈值。
2. 已在 system prompt 中加入 DeepSeek 工具调用格式、编辑策略和错误恢复约束。
3. 已增加 DeepSeek-only 模型能力表：`deepseek-chat`、`deepseek-reasoner`。
4. 已记录并展示 token usage、工具成功/失败数、压缩次数、错误类型字段。
5. 已增加离线 mock DeepSeek server 测试；受当前沙箱 loopback 限制，该测试默认 ignored，可在允许本地 TCP 的环境单独运行。

## 推荐借鉴 cc-haha 的模块

不建议直接迁移大块代码，但可以参考这些设计方向：

| cc-haha 区域 | 借鉴点 | Open-Agent 对应方向 |
|---|---|---|
| `src/tools/BashTool/` | Bash 权限、危险命令、语义检查 | 强化 `crates/oa-core/src/tools/bash.rs` 及审批流 |
| `src/tools/PowerShellTool/` | Windows 专用 Shell 语义 | 后续拆出 Windows shell 工具 |
| `desktop/src/components/chat/` | 工具展示、Diff、消息渲染 | 完善 `src/components/chat/` |
| `desktop/src/components/workspace/` | 工作区状态和文件操作 | 增加 Open-Agent 工作区面板 |
| `scripts/quality-gate/` | 质量门禁组织方式 | 建立轻量 `verify` 和分层检查 |
| `src/services/compact/` | 自动压缩测试和上下文预算 | 强化 `agent/compaction.rs` |

## 推荐验收标准

当以下条件满足时，可以认为 Open-Agent 已经从“能跑 DeepSeek Agent”进入“可长期用于真实代码仓库”的阶段：

1. 任意 Shell 命令都有明确权限决策，危险命令会阻断或要求审批。
2. 任意文件写入/编辑都有 diff，可在 UI 中审查。
3. DeepSeek 的流式输出、tool calling、错误恢复都有 fixture tests。
4. 用户能看到当前上下文、token 使用、压缩摘要和工具时间线。
5. `bun run verify` 能在本地稳定验证核心行为。
6. 一个真实项目中连续执行读文件、改代码、跑测试、修复错误、展示 diff 的流程可稳定完成。

## 总结

Open-Agent 的最佳路线不是变成另一个 `cc-haha`，而是成为一个聚焦 DeepSeek 的高可靠桌面编程 Agent。

短期应继续投入 Shell 权限持久化、文件 Diff 审批细节、DeepSeek tool calling 稳定性、上下文可视化和质量门禁。远程、IM、多 provider、Computer Use 等能力可以作为未来扩展，但不应干扰当前 DeepSeek-only 核心体验的打磨。
