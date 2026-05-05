# Open-Agent 模块文档

## `oa-core` crate（核心逻辑）

### agent/ — Agent 引擎

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明，统一导出 |
| `engine.rs` | **思考-行动-观察循环的核心编排器**。管理对话状态、LLM 客户端和工具注册表。循环执行直到获得纯文本回复或发生错误。 |
| `state.rs` | `AgentState` 状态机：`Idle` → `Thinking` → `ExecutingTool` → `Responding` → `Done` / `Error`。状态转换方法和展示文本。 |
| `compaction.rs` | **上下文窗口管理**：统计每条消息的 token 数，判断是否需要压缩，对旧消息进行摘要，保留系统提示词、工具结果和最近 N 条消息。 |

### llm/ — LLM 集成层

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明，统一导出 |
| `client.rs` | **HTTP 客户端**，封装 `reqwest`。方法：`chat()`（非流式）、`chat_stream()`（SSE 流式）。处理认证（Bearer Token）、超时、重试和错误转换。 |
| `types.rs` | 核心类型：`ChatMessage`、`Role`、`ToolCall`、`LLMRequest`、`LLMResponse`、`Chunk`（流式增量）。全部实现 Serde 序列化，对应 OpenAI 在线格式。 |
| `token_counter.rs` | Token 计数，使用 `tiktoken-rs`（cl100k_base 编码）。提供消息和工具 schema 的近似 token 统计。 |

### tools/ — 工具系统

| 文件 | 职责 |
|---|---|
| `mod.rs` | **工具系统核心**：`Tool` trait 定义、`ToolOutput` 结构体、`ToolRegistry` 注册表。 |
| `read_file.rs` | **读取文件**：路径校验（防目录穿越）、支持 offset + limit 分页读取大文件。 |
| `write_file.rs` | **写入文件**：创建或覆盖文件，路径校验。 |
| `edit_file.rs` | **编辑文件**：支持查找替换和行范围插入/删除。 |
| `list_dir.rs` | **列出目录**：返回文件名、类型、大小、修改时间。支持深度控制。 |
| `bash.rs` | **执行 Shell 命令**：通过 `tokio::process::Command` 生成子进程。可配置超时和权限控制。 |
| `grep.rs` | **代码搜索**：基于模式的文件内容搜索，支持 glob 过滤。 |
| `glob.rs` | **文件模式匹配**：按 glob 模式查找文件，供 LLM 探索项目结构。 |

### project/ — 项目上下文感知

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明，统一导出 |
| `scanner.rs` | **项目扫描**：文件树（深度限制）、文件类型检测、README/构建配置发现。 |
| `git.rs` | **Git 集成**（使用 `gix` crate）：`status()`、`diff()`、`log()`、`current_branch()`、`get_repo_root()`。 |
| `context.rs` | **构建上下文注入负载**：组合 git 状态、项目结构、相关文件内容、用户/系统指令。 |

### config/ — 配置管理

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明，统一导出 |
| `settings.rs` | `AppConfig` 结构体（TOML/JSON 序列化）：`LlmConfig`、`ContextConfig`、`AgentConfig`。 |
| `file.rs` | **配置文件 I/O**：平台路径（`~/.config/open-agent/config.toml`），启动加载，变更保存。环境变量覆盖 API Key。 |
| `feature_flags.rs` | `FeatureFlags` 结构体，布尔字段和相关运行时检查。 |

### conversation/ — 对话管理

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明，统一导出 |
| `store.rs` | `ConversationStore`：内存中 `HashMap<ConversationId, Conversation>`。增删改查操作。 |
| `message.rs` | `Message` 枚举：`User`、`Assistant`、`Tool`。`Conversation` 结构体（消息列表 + 元数据）。 |


| `summary.rs` | **对话摘要**：根据首条用户消息生成对话标题。 |

### error.rs — 统一错误类型

使用 `thiserror` 定义 `AgentError` 枚举：
- `Llm(LlmError)` — LLM API 错误（HTTP、认证、限流）
- `Tool(String)` — 工具执行错误
- `Config(ConfigError)` — 配置错误
- `Io(io::Error)` — I/O 错误
- `ContextWindowExceeded` — 上下文超限
- `Cancelled` — 用户取消

## `oa-tauri` crate（Tauri 二进制 + IPC 桥接）

| 文件 | 职责 |
|---|---|
| `main.rs` | **Tauri 入口**：构造 Tauri 应用，注册命令，初始化状态。 |
| `lib.rs` | Tauri 应用构建器：初始化 `AppState`，注册所有命令处理器，配置日志，设置插件系统。 |
| `state.rs` | `AppState` 结构体（Tauri 管理状态）：`ConversationStore`、`AppConfig`、`ToolRegistry`、`CancellationToken`。 |
| `events.rs` | **事件发射辅助函数**：`emit_thinking()`、`emit_token()`、`emit_tool_call()`、`emit_tool_result()`、`emit_message()`、`emit_done()`、`emit_error()`。 |

### commands/ — Tauri IPC 命令处理器

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明 |
| `chat.rs` | **对话命令**：`send_message`（核心命令，启动 agent 循环）、`cancel_generation`、`get_conversation_history`、`list_conversations`、`delete_conversation`、`new_conversation` |
| `config.rs` | **配置命令**：`get_config`、`update_config`（校验并持久化） |
| `project.rs` | **项目命令**：`get_project_context`、`get_git_status` |
| `tools.rs` | **工具命令**：`list_available_tools`（返回 schema 供 UI 展示）、`execute_tool`（调试用直接执行） |
| `system.rs` | **系统命令**：`get_system_info`（OS、版本、内存） |

## 前端（React + TypeScript）

### 组件树

| 目录 | 组件 | 职责 |
|---|---|---|
| `layout/` | `AppShell` | 主布局网格（侧边栏 + 主区域 + 状态栏） |
| | `Sidebar` | 对话列表 + 新建按钮 + 设置入口 |
| | `StatusBar` | Agent 状态指示、Token 计数、当前模型 |
| | `EmptyState` | 无活跃对话时的欢迎页 |
| `chat/` | `ChatView` | 消息列表 + 输入区 |
| | `MessageList` | 可滚动的消息容器 |
| | `MessageBubble` | 单条消息（区分用户/助手/工具） |
| | `UserMessage` | 用户消息格式化 |
| | `AssistantMessage` | 助手文本回复 |
| | `StreamingMessage` | 流式 token 动画显示 |
| | `ToolCallCard` | 可展开的工具调用展示（参数、状态、结果） |
| | `ToolResultCard` | 工具执行结果展示（折叠/展开） |
| | `ChatInput` | 输入框 + 发送/取消按钮 |
| | `CodeBlock` | 语法高亮代码块 |
| `conversation/` | `ConversationList` | 侧边栏对话列表 |
| | `ConversationItem` | 单个对话条目 |
| | `DeleteDialog` | 删除确认对话框 |
| `settings/` | `SettingsPanel` | 设置面板（模态窗/抽屉） |
| | `ApiKeyInput` | API Key 输入（脱敏显示） |
| | `ModelSelector` | 模型下拉选择 |
| | `TemperatureSlider` | 温度参数滑块 |
| | `SystemPromptEditor` | 系统提示词编辑器 |
| | `FeatureFlagToggles` | 功能开关切换 |
| `project/` | `ProjectSidebar` | 项目上下文侧边栏 |
| | `GitStatusPanel` | Git 变更展示 |
| | `FileTree` | 项目文件树 |

### Hooks

| Hook | 返回值 | 内部机制 |
|---|---|---|
| `useChat()` | `{ messages, sendMessage, cancel, isGenerating, agentState }` | 控制 chat store，调用 `invoke('send_message')`，监听 `agent:*` 事件 |
| `useConfig()` | `{ config, updateConfig, isLoading }` | 挂载时调用 `invoke('get_config')`，保存时调用 `invoke('update_config')` |
| `useProject(path)` | `{ project, gitStatus, refresh }` | 调用 `invoke('get_project_context')` 和 `invoke('get_git_status')` |
| `useTauriEvent(event, handler)` | cleanup 函数 | 挂载时 `listen(event, handler)`，卸载时 `unlisten` |

### Stores（Zustand）

| Store | 核心状态 | 操作 |
|---|---|---|
| `chatStore` | `conversations`, `activeId`, `messages`, `isGenerating`, `agentState`, `streamBuffer` | `sendMessage`, `cancel`, `switchConversation`, `deleteConversation`, `newConversation`, `appendToken`, `appendToolCall` |
| `configStore` | `config`, `isDirty` | `loadConfig`, `updateConfig`, `resetDefaults` |
| `projectStore` | `projectContext`, `gitStatus` | `loadProject`, `refreshGitStatus` |

### Types

| 文件 | 内容 |
|---|---|
| `chat.ts` | `Message`、`Conversation`、`Role`、`AgentState` |
| `tool.ts` | `ToolDefinition`、`ToolCall`、`ToolOutput` |
| `config.ts` | `AppConfig`、`LlmConfig`、`AgentConfig`、`FeatureFlags` |
| `events.ts` | 所有 Tauri 事件负载类型 |

## 关键 Rust Trait

### `Tool` trait

```rust
#[async_trait]
pub trait Tool: Send + Sync {
    /// 工具名称（function-calling 中使用）
    fn name(&self) -> &'static str;

    /// 给 LLM 阅读的工具描述
    fn description(&self) -> &'static str;

    /// 参数 JSON Schema（OpenAI parameters 字段）
    fn schema(&self) -> serde_json::Value;

    /// 执行工具，传入已解析的 JSON 参数
    async fn call(&self, args: serde_json::Value) -> ToolOutput;
}
```

## 关键 Rust 结构体

### `AgentEngine`

Agent 引擎结构体，持有：
- `conversation_id: Uuid`
- `llm_client: LlmClient`
- `tool_registry: Arc<ToolRegistry>`
- `config: Arc<AppConfig>`
- `state: AgentState`
- `cancellation_token: CancellationToken`

### `AppState`

Tauri 管理状态，持有：
- `conversation_store: Arc<Mutex<ConversationStore>>`
- `config: Arc<RwLock<AppConfig>>`
- `tool_registry: Arc<ToolRegistry>`
- `cancellation_token: Arc<AtomicCell<Option<CancellationToken>>>`
