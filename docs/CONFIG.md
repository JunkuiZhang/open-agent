# Open-Agent 配置文档

Open-Agent 当前定位为 DeepSeek-first / DeepSeek-only 桌面编程 Agent。配置仍保留 OpenAI-compatible 的 `base_url` 字段，目的是适配 DeepSeek API 形态和测试 mock，不表示近期要扩展多 provider。

## 配置文件位置

| 平台 | 路径 |
|---|---|
| Linux | `~/.config/open-agent/config.toml` |
| macOS | `~/Library/Application Support/open-agent/config.toml` |
| Windows | `%APPDATA%\open-agent\config.toml` |

`OPEN_AGENT_API_KEY` 会覆盖配置文件中的空 API Key。

## 当前 TOML 结构

```toml
[llm]
api_key = "sk-..."
model = "deepseek-chat"
base_url = "https://api.deepseek.com/v1"
max_tokens = 4096
temperature = 0.7

[context]
window_size = 64000
compaction_strategy = "truncate_with_notice" # truncate_with_notice | drop_oldest
keep_recent_messages = 20

[agent]
system_prompt = ""
max_tool_rounds = 25
tool_timeout_ms = 30000
permission_mode = "edit" # auto | edit | plan
max_tokens = 4096
temperature = 0.7

[features]
mcp_support = false
multi_model = false
streaming = true
tool_visualization = true
workspace_aware = true

[[models]]
id = "default"
name = "DeepSeek Chat"
api_key = ""
base_url = "https://api.deepseek.com/v1"
model = "deepseek-chat"
max_tokens = 4096
temperature = 0.7
context_window = 64000
# reasoning_effort = "high" # high | max，仅 deepseek-reasoner 等需要时设置

[[agents]]
id = "coder"
name = "编程助手"
model_id = "default"
system_prompt = ""
max_tool_rounds = 25
tool_timeout_ms = 30000
permission_mode = "edit"
```

## DeepSeek 模型能力

默认模型能力由 `crates/oa-core/src/llm/deepseek.rs` 集中维护：

| 模型 | 上下文窗口 | 默认输出 | reasoning_effort | 压缩阈值 |
|---|---:|---:|---|---:|
| `deepseek-chat` | 64k | 4096 | 否 | 80% |
| `deepseek-reasoner` | 64k | 4096 | 是 | 75% |

未知 DeepSeek-compatible 模型会回退到 `deepseek-chat` 的保守默认值。

## 权限模式

| 模式 | 行为 |
|---|---|
| `auto` | 自动执行工具 |
| `edit` | 只读工具自动执行，写入、Shell、MCP ask 工具需要审批 |
| `plan` | 只读探索、计划文件和 todo 工具可用；写代码和执行命令会被阻止 |

Bash 审批会展示风险级别和原因。持久化命令前缀白名单仍是后续增强项。

## 质量脚本

```bash
bun run check:frontend
bun run check:core
bun run check:tauri
bun run verify
```

`verify` 当前执行前端构建、Rust workspace 测试和 Tauri crate 检查。
