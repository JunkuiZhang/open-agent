# Open-Agent 功能列表

> **说明**：此文件是功能跟踪表。在这里添加你想要的功能，然后根据此列表更新相关模块和文档。
>
> 状态图例：🟢 已实现  |  🟡 开发中  |  🔵 已计划  |  ⚪ 待规划

## 核心功能

| # | 功能 | 状态 | 优先级 | 依赖项 | 备注 |
|---|---|---|---|---|---|
| 1 | Agentic Loop（思考-行动-观察循环） | 🟡 开发中 | P0 | LLM 客户端、工具系统 | `agent/engine.rs` 已实现，含状态机、EventEmitter trait、NoOpEmitter |
| 2 | DeepSeek API 集成（OpenAI 兼容格式） | 🟢 已实现 | P0 | 无 | `llm/types.rs` + `llm/client.rs`，支持 chat + streaming + 重试 |
| 3 | 工具系统（Tool Use） | 🟡 开发中 | P0 | Agent 引擎 | 7 个工具已实现，含路径校验和测试 |
| 4 | 流式 Token 输出 | 🟡 开发中 | P0 | LLM 客户端 SSE | `client.rs:chat_stream()` 已实现 SSE 流解析 |
| 5 | 配置管理 | 🟢 已实现 | P0 | 无 | `config/settings.rs`（AppConfig + TOML 序列化）、`config/file.rs`（读写 + 平台路径）、环境变量覆盖 |
| 6 | 对话管理（CRUD） | 🟢 已实现 | P0 | 无 | `conversation/message.rs`（Message/Conversation 类型）、`conversation/store.rs`（JSON 持久化 + 索引）、`conversation/summary.rs`（标题/摘要生成） |

## 用户体验

| # | 功能 | 状态 | 优先级 | 依赖项 | 备注 |
|---|---|---|---|---|---|
| 7 | 对话界面 | 🟢 已实现 | P0 | 流式输出 | ChatView + MessageList + ChatInput |
| 8 | 工具调用可视化 | 🟡 开发中 | P1 | 工具系统 | 工具结果使用 details 折叠显示 |
| 9 | 代码块语法高亮 | ⚪ 待规划 | P1 | 对话界面 | 后续迭代 |
| 10 | Markdown 渲染 | ⚪ 待规划 | P1 | 对话界面 | 后续迭代 |
| 11 | 对话侧边栏 | 🟢 已实现 | P1 | 对话管理 | 对话列表 + 新建/删除/切换 |
| 12 | 设置面板 | 🟢 已实现 | P1 | 配置管理 | 模态窗，API Key/模型/温度/系统提示词/工具轮次 |
| 13 | 生成取消 | 🟢 已实现 | P1 | Agent 引擎 | ChatInput 取消按钮 + cancel_generation 命令 |
| 14 | 状态栏 | 🟢 已实现 | P2 | Agent 引擎 | 状态指示 + 模型名 |
| 15 | 欢迎页 | 🟢 已实现 | P2 | 无 | EmptyState + 开始新对话按钮 |

## 项目上下文

| # | 功能 | 状态 | 优先级 | 依赖项 | 备注 |
|---|---|---|---|---|---|
| 16 | Git 状态感知 | 🟢 已实现 | P1 | git CLI | `project/git.rs`，gix + git CLI 双通道，分支/变更/提交 |
| 17 | 项目结构扫描 | 🟢 已实现 | P1 | 无 | `project/scanner.rs`，文件树、项目类型、构建配置检测 |
| 18 | 上下文自动注入 | 🟢 已实现 | P1 | Git 状态、项目扫描 | `project/context.rs`，`build_context_text()` 生成 `<project_context>` XML |
| 19 | 项目侧边栏 | 🔵 已计划 | P2 | Git 状态、项目扫描 | GitStatusPanel、FileTree |

## 上下文窗口

| # | 功能 | 状态 | 优先级 | 依赖项 | 备注 |
|---|---|---|---|---|---|
| 20 | Token 计数 | 🟢 已实现 | P1 | 无 | `llm/token_counter.rs` 已实现，含测试 |
| 21 | 上下文窗口压缩 | 🟢 已实现 | P1 | Token 计数 | `agent/compaction.rs` + `engine.rs:compact_if_needed()`，Summary/DropOldest |
| 22 | 对话摘要生成 | 🔵 已计划 | P2 | LLM 客户端 | 用于压缩时生成摘要和对话标题 |

## 安全

| # | 功能 | 状态 | 优先级 | 依赖项 | 备注 |
|---|---|---|---|---|---|
| 23 | API Key 安全存储 | 🔵 已计划 | P0 | 无 | secrecy::SecretString + 文件权限 600 |
| 24 | 路径校验（防目录穿越） | 🔵 已计划 | P0 | 无 | 所有文件工具使用 canonicalize 校验 |
| 25 | Shell 命令权限控制 | 🔵 已计划 | P1 | 无 | 允许/禁止命令列表，首次执行确认 |
| 26 | 工具执行超时 | 🔵 已计划 | P1 | 无 | 默认 30 秒，可配置 |
| 27 | 工具结果截断 | 🔵 已计划 | P2 | 无 | 超过 4000 字符截断 |

## 高级功能（未来）

| # | 功能 | 状态 | 优先级 | 依赖项 | 备注 |
|---|---|---|---|---|---|
| 28 | MCP 协议支持 | ⚪ 待规划 | P2 | 工具系统 | 从 MCP 服务器加载额外工具 |
| 29 | 多模型/多提供商切换 | ⚪ 待规划 | P2 | LLM 客户端 | 支持 OpenAI、Anthropic 等 |
| 30 | 深色/浅色主题 | ⚪ 待规划 | P2 | 无 | CSS 变量 + Tailwind dark: 修饰符 |
| 31 | 多工作空间支持 | ⚪ 待规划 | P3 | 项目上下文 | 同时打开多个项目目录 |
| 32 | CLI 前端 | ⚪ 待规划 | P3 | oa-core | 复用核心逻辑，构建命令行版本 |
| 33 | VS Code 扩展 | ⚪ 待规划 | P3 | oa-core | 复用核心逻辑 |
| 34 | 对话导出 | ⚪ 待规划 | P3 | 对话管理 | Markdown/JSON 格式导出 |
| 35 | 自定义工具 | ⚪ 待规划 | P3 | 工具系统 | 用户自定义工具配置 |
| 36 | 记忆系统 | ⚪ 待规划 | P3 | 对话管理 | 跨对话持久化记忆 |
| 37 | 本地模型支持 | ⚪ 待规划 | P4 | LLM 客户端 | ollama 等本地推理 |
| 38 | 图片/多模态输入 | ⚪ 待规划 | P4 | LLM 客户端 | 需要支持多模态的模型 |
| 39 | 语音输入 | ⚪ 待规划 | P4 | 无 | Web Speech API |

---

## 更新日志

| 日期 | 更新内容 |
|---|---|
| 2026-05-04 | LLM 客户端模块实现：`llm/types.rs`（OpenAI 在线格式类型）、`llm/client.rs`（chat + chat_stream + SSE 解析）、`llm/token_counter.rs`（tiktoken-rs 集成 + 测试） |
| 2026-05-04 | 工具系统实现：`read_file`、`write_file`、`edit_file`、`list_dir`、`bash`、`grep`、`glob` 共 7 个工具，含路径安全校验（validate_path） |
| 2026-05-04 | Agent 引擎实现：`agent/state.rs`（状态机）、`agent/engine.rs`（思考-行动-观察循环 + EventEmitter trait + NoOpEmitter）、`agent/compaction.rs`（上下文压缩），含 CancelToken 支持 |
| 2026-05-04 | 配置管理实现：`config/settings.rs`（AppConfig/LlmConfig/AgentConfig/ContextConfig/FeatureFlags + TOML 序列化）、`config/file.rs`（平台路径读写 + 600 权限）、`config/feature_flags.rs`（运行时检查）。engine.rs 已统一使用此配置模块 |
| 2026-05-04 | 对话管理实现：`conversation/message.rs`（Message 枚举 + Conversation 结构体 + ChatMessage 转换）、`conversation/store.rs`（ConversationStore + JSON 持久化 + index.json 索引）、`conversation/summary.rs`（标题生成 + 消息摘要） |
| 2026-05-04 | Tauri 桥接层实现：`state.rs`（AppState + TauriEventEmitter）、`events.rs`（事件常量）、`commands/`（chat/config/project/tools/system 共 12 个 IPC 命令）、`lib.rs`（应用构建 + 插件注册）、`main.rs`（入口）。oa-core 全部模块已串联 |
| 2026-05-04 | 项目上下文实现：`project/scanner.rs`（文件树/项目类型/构建配置检测）、`project/git.rs`（gix + git CLI 双通道，分支/变更/提交）、`project/context.rs`（上下文注入文本）、`tools/project_context.rs`（新增工具）。Tauri get_project_context 命令已接入 |
| 2026-05-04 | React 前端实现：AppShell 布局 + Sidebar（对话列表/新建/删除）+ ChatView/MessageList/ChatInput + StatusBar + EmptyState + SettingsPanel（模态窗配置面板）。Tailwind v4、Zustand 状态管理、Tauri 事件监听、Vite 构建通过 |
| 2026-05-05 | Slash 命令系统：`lib/slashCommands.ts`（命令注册表 + /open-project /workspace /help）、ChatInput 斜杠检测+下拉建议+键盘导航、Tauri workspace 命令（set/get/open_folder_dialog）、AppState 添加 workspace_path + workspace:changed 事件 |

---

> **使用指南**：
> 1. 在此文件中添加/修改功能条目
> 2. 根据变更更新 `ARCHITECTURE.md`、`MODULES.md` 等相关文档
> 3. 根据变更更新 `TOOL_PROTOCOL.md`（若涉及新工具）
> 4. 根据变更更新 `CONFIG.md`（若涉及新配置项）
> 5. 根据变更更新 `FRONTEND.md`（若涉及新 UI 组件）
