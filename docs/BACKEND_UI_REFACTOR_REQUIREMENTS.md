# Backend API Requirements for Next-Gen UI Refactoring

## 1. 背景与目标 (Context & Goal)
前端 UI 正在经历一次重大架构重构，从传统的“聊天框”升级为类似 Cursor / Zed 的 **三栏全景式工作台 (3-Panel Workspace)**：
- **左侧 (Context Radar)**：展示 Agent 当前记忆中的上下文（引入的文件、Token 使用状态）。
- **中间 (Agent Stream)**：展示可交互的任务树（Task Tree）和主对话流。
- **右侧 (Canvas & Diff Engine)**：展示代码对比（Side-by-side Diff）和可视化预览。

为了支撑这个全新的 UI，我们需要后端（Rust/Tauri 层）配合进行升级，提供更结构化的事件流和更精细的文件修改控制权。请根据以下三个核心需求，设计并实现相关的核心逻辑、Tauri Commands 以及 Event 机制。

---

## 2. 核心需求说明

### 需求一：结构化 Agent 执行状态 (支撑 Task Tree)
目前，Agent 的状态和工具调用结果大多以纯文本或原始大模型返回的形式混杂在消息流中。为了在前端渲染清晰的任务进度树，我们需要后端在执行 `agent loop` 时抛出结构化的状态变更事件。

**期望的 Tauri Events (建议结构，具体由你实现定夺)**:
- `agent:task_started`: 当 Agent 解析出用户的意图并开始一个高层任务时。
- `agent:tool_call_started`: 当 Agent 决定调用某个具体工具时（包含工具名和参数）。
- `agent:tool_call_finished`: 工具调用完成，返回结果。
- `agent:state_changed`: Agent 整体状态流转（例如 `Thinking` -> `Executing Tool` -> `Responding` -> `Idle`）。

**目标**：前端能够通过监听这些事件，实时在中间面板绘制出一个类似进度条和折叠面板的“任务执行树”。

### 需求二：实现“提议 - 批准 (Propose-then-Apply)”的文件修改机制 (支撑右侧 Diff 画布)
对于自动模式（Auto），Agent 可以直接改文件。但对于编辑模式（Edit），我们需要彻底改变现有的修改逻辑。Agent 不应再“暗中”执行文件修改操作，而是需要通过一个中间的审查机制。

**实现思路**：
1. **拦截修改操作**：当 Agent 试图使用工具修改文件内容时，后端不直接落盘。
2. **生成 Diff Proposal**：后端在内存中比对原始内容和修改后的内容，生成一个唯一的 `edit_id`。
3. **推送到前端**：触发一个 `agent:propose_edit` 事件，携带 `edit_id`、文件路径、原始内容和新内容（或者统一的 Diff 结构）。
4. **前端批准 API**：前端用户在右侧画布比对完毕并点击“接受”后，调用一个新增的 Tauri Command（如 `apply_proposed_edit(edit_id)`），此时后端才真正将内容写入文件。如果有拒绝操作，可调用 `reject_proposed_edit(edit_id)`。

### 需求三：Context Radar API (支撑左侧上下文监控)
前端需要知道 Agent 目前的“大脑”里装了什么，以便在左侧直观地展示给用户。

**期望的 Tauri Command**:
- `get_active_context()`: 返回当前对话生命周期中，Agent 已经读取、修改或加载入 Prompt Context 的本地文件列表。
  - **建议返回值结构**：包含文件路径数组，最好能附带每个文件占据的 Token 大约估算值。
- 当 Agent 动态读取了新文件时，最好也能触发一个 `context:updated` 事件，通知前端拉取最新数据。

---

## 3. 约束与建议
- **不要破坏现有的核心 Agent Loop**：尽量在不影响核心并发逻辑的前提下，以“挂载 Hook”或发出广播事件的方式实现状态监控。
- **与前端解耦**：前端不关心后端是如何合并 Diff 或是如何实现多 Agent 调度的。前端只关心：收到标准事件 -> 渲染 UI -> 做出选择并调用 Command 回传结果。你可以自由决定内部数据结构，只需保证 Tauri 接口层清晰即可。
- 完成这些改动后，可以先用简单的单元测试或者 CLI log 验证流程。一旦接口就绪，前端工程师将立即接管并完成 UI 绑定。
