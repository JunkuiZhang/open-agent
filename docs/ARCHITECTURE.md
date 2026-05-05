# Open-Agent 架构文档

## 整体架构

```
┌──────────────────────────────────────────────────────────────────┐
│                    Tauri 桌面应用                                │
│                                                                  │
│  ┌─────────────────────┐     ┌──────────────────────────────┐   │
│  │   前端（React）      │     │      Rust 后端               │   │
│  │                     │     │                              │   │
│  │  ┌───────────────┐  │     │  ┌────────────────────────┐  │   │
│  │  │ ChatView      │  │ IPC │  │ oa-tauri               │  │   │
│  │  │ SettingsPanel │◄─┼─────┼─►│  - 命令处理器           │  │   │
│  │  │ ProjectSidebar│  │     │  │  - 事件发射器           │  │   │
│  │  │ StatusBar     │  │     │  │  - 状态管理             │  │   │
│  │  └───────────────┘  │     │  └───────────┬────────────┘  │   │
│  │        ▲            │     │              │               │   │
│  │        │ 事件流      │     │              ▼               │   │
│  │  ┌─────┴─────────┐  │     │  ┌────────────────────────┐  │   │
│  │  │ Zustand Store │  │     │  │ oa-core                │  │   │
│  │  │ - chatStore   │  │     │  │  - Agent 引擎          │  │   │
│  │  │ - configStore │  │     │  │  - LLM 客户端          │  │   │
│  │  │ - projectStore│  │     │  │  - 工具系统            │  │   │
│  │  └───────────────┘  │     │  │  - 项目上下文          │  │   │
│  └─────────────────────┘     │  │  - 对话管理            │  │   │
│                              │  │  - 配置管理            │  │   │
│                              │  └────────────────────────┘  │   │
│                              └──────────────────────────────┘   │
└──────────────────────────────────────────────────────────────────┘
                                      │
                                      │ HTTP (OpenAI 兼容格式)
                                      ▼
                           ┌─────────────────────┐
                           │   DeepSeek API      │
                           │   (或任意兼容服务)   │
                           └─────────────────────┘
```

## 数据流

### Agentic Loop（思考-行动-观察循环）

```
用户输入
    │
    ▼
┌─────────────────────────────────────────────────────────────┐
│                    Agent 引擎                                │
│                                                             │
│   ┌──────────┐      ┌──────────┐      ┌───────────┐        │
│   │  思考     │─────►│  行动     │─────►│  观察      │        │
│   │ THINK    │      │ ACT      │      │ OBSERVE   │        │
│   │          │      │          │      │           │        │
│   │ 构建请求 │      │ 解析响应 │      │ 检查上下文│        │
│   │ 发送 LLM │      │          │      │ 窗口用量  │        │
│   │          │      │ 若含工具 │      │           │        │
│   │          │      │ 调用：   │      │ 若接近上限│        │
│   │          │      │ 执行工具 │      │ → 压缩    │        │
│   │          │      │          │      │           │        │
│   │          │      │ 若无工具 │      │ 若纯文本  │        │
│   │          │      │ 调用：   │      │ → 完成    │        │
│   │          │      │ → 观察   │      │           │        │
│   └──────────┘      └──────────┘      └───────────┘        │
│        │                  │                  │              │
│        ▼                  ▼                  ▼              │
│   发射事件：         发射事件：         发射事件：           │
│   agent:thinking    agent:tool_call    agent:done           │
│   agent:token       agent:tool_result  agent:message        │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### 事件流模型

后端通过 Tauri 事件系统向前端推送实时更新：

| 事件名 | 含义 | 负载 |
|---|---|---|
| `agent:thinking` | 正在发送请求给 LLM | `{ request_id, message_count, tool_count }` |
| `agent:token` | 流式输出的单个 token | `{ delta, index }` |
| `agent:tool_call` | LLM 请求执行工具 | `{ id, name, arguments }` |
| `agent:tool_result` | 工具执行完成 | `{ name, content, is_error, duration_ms }` |
| `agent:message` | 助手完整文本回复 | `{ role, content, tool_calls, usage }` |
| `agent:done` | 本轮生成结束 | `{ conversation_id, usage }` |
| `agent:error` | 发生错误 | `{ message, code, recoverable }` |

### IPC 命令流

前端通过 `invoke()` 调用后端命令：

```
前端 invoke('send_message', { conversation_id, message })
    │
    ▼
后端 chat::send_message()
    │
    ├── 追加用户消息到对话历史
    ├── 启动 AgentEngine::run()（后台 tokio 任务）
    ├── 返回 conversation_id（立即）
    └── 在后台任务中持续发射事件...
```

## 技术栈

| 层 | 技术 | 说明 |
|---|---|---|
| 桌面框架 | Tauri 2.x | 跨平台桌面应用（WebView + Rust） |
| 后端语言 | Rust (edition 2024) | 类型安全、高性能 |
| 异步运行时 | Tokio | Rust 异步标准 |
| LLM 协议 | OpenAI 兼容 HTTP API | 支持 DeepSeek 及其他兼容服务 |
| HTTP 客户端 | reqwest | 支持 JSON + SSE 流 |
| 前端框架 | React 19 | 组件化 UI |
| 前端语言 | TypeScript 5.7 | 类型安全 |
| 状态管理 | Zustand 5 | 轻量响应式状态 |
| 样式方案 | Tailwind CSS 4 | 实用优先的 CSS |
| 构建工具 | Vite 6 | 快速开发构建 |
| 代码高亮 | react-syntax-highlighter | Markdown 代码块渲染 |

## 工作空间布局

```
open-agent/
├── Cargo.toml                  # 虚拟工作空间清单
├── crates/
│   ├── oa-core/                # 核心逻辑（无 Tauri 依赖）
│   └── oa-tauri/               # Tauri 二进制 + IPC 桥接
├── src/                        # React 前端（Vite 构建）
├── docs/                       # 项目文档
├── package.json                # Node 依赖
└── index.html                  # Vite 入口 HTML
```

### 为什么两个 crate

- `oa-core` 不依赖 Tauri，可脱离桌面环境单独测试
- 未来可复用 `oa-core` 构建 CLI 前端或 VS Code 扩展
- `oa-tauri` 是薄层，仅负责 IPC 桥接和事件转发
