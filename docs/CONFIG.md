# Open-Agent 配置文档

## 配置文件位置

| 平台 | 路径 |
|---|---|
| Linux | `~/.config/open-agent/config.toml` |
| macOS | `~/Library/Application Support/open-agent/config.toml` |
| Windows | `%APPDATA%\open-agent\config.toml` |

使用 `dirs` crate 自动获取平台路径。

## 配置加载优先级

从高到低：

1. **命令行参数**（未来实现）
2. **环境变量** `OPEN_AGENT_API_KEY` — 覆盖文件中的 API Key
3. **配置文件** — 平台路径下的 `config.toml`
4. **硬编码默认值** — 在 `impl Default for AppConfig` 中定义

## 配置 Schema（TOML 格式）

```toml
# ~/.config/open-agent/config.toml

[llm]
api_key = "sk-..."              # DeepSeek API 密钥（可用环境变量 OPEN_AGENT_API_KEY 覆盖）
model = "deepseek-chat"         # 模型标识符
base_url = "https://api.deepseek.com/v1"
max_tokens = 4096
temperature = 0.7

[context]
window_size = 64000             # 触发压缩的 token 阈值
compaction_strategy = "summary" # "summary" | "drop_oldest"
keep_recent_messages = 20       # 压缩时保留的最近消息数

[agent]
system_prompt = """
你是一个 AI 编程助手。你帮助用户编写、理解和调试代码。
你有权使用工具来读取和编辑文件、执行 shell 命令、搜索代码。
在执行操作之前，请先解释你的思路。
"""
max_tool_rounds = 25            # 每条用户消息最大工具调用轮数
tool_timeout_ms = 30000         # 工具默认执行超时（毫秒）

[features]
mcp_support = false             # MCP 协议支持（未来）
multi_model = false             # 多提供商切换（未来）
streaming = true                # Token 流式输出
tool_visualization = true       # 在 UI 中展示工具调用
workspace_aware = true          # 自动注入项目上下文
```

## Rust 结构体定义

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub llm: LlmConfig,
    pub context: ContextConfig,
    pub agent: AgentConfig,
    pub features: FeatureFlags,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    /// API 密钥（SecretString 防止在日志中泄露）
    pub api_key: SecretString,
    /// 模型标识符，默认 "deepseek-chat"
    pub model: String,
    /// API 基础 URL，默认 "https://api.deepseek.com/v1"
    pub base_url: String,
    /// 每轮最大生成 token 数，默认 4096
    pub max_tokens: u32,
    /// 温度参数（0-2），默认 0.7
    pub temperature: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    /// 触发压缩的 token 阈值，默认 64000
    pub window_size: usize,
    /// 压缩策略，默认 Summary
    pub compaction_strategy: CompactionStrategy,
    /// 压缩时保留的最近消息数，默认 20
    pub keep_recent_messages: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CompactionStrategy {
    /// 对旧消息进行摘要
    Summary,
    /// 直接丢弃最旧的消息（保留系统提示词和工具结果）
    DropOldest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    /// 系统提示词
    pub system_prompt: String,
    /// 每条用户消息最大工具调用轮数，默认 25
    pub max_tool_rounds: u32,
    /// 工具默认执行超时（毫秒），默认 30000
    pub tool_timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureFlags {
    /// MCP 协议支持
    pub mcp_support: bool,
    /// 多模型/多提供商切换
    pub multi_model: bool,
    /// Token 流式输出
    pub streaming: bool,
    /// UI 中展示工具调用详情
    pub tool_visualization: bool,
    /// 自动注入项目上下文
    pub workspace_aware: bool,
}
```

## 默认值

```rust
impl Default for AppConfig {
    fn default() -> Self {
        Self {
            llm: LlmConfig {
                api_key: SecretString::new(String::new()),
                model: "deepseek-chat".into(),
                base_url: "https://api.deepseek.com/v1".into(),
                max_tokens: 4096,
                temperature: 0.7,
            },
            context: ContextConfig {
                window_size: 64000,
                compaction_strategy: CompactionStrategy::Summary,
                keep_recent_messages: 20,
            },
            agent: AgentConfig {
                system_prompt: "你是一个 AI 编程助手。你帮助用户编写、理解和调试代码。你有权使用工具来读取和编辑文件、执行 shell 命令、搜索代码。在执行操作之前，请先解释你的思路。".into(),
                max_tool_rounds: 25,
                tool_timeout_ms: 30000,
            },
            features: FeatureFlags {
                mcp_support: false,
                multi_model: false,
                streaming: true,
                tool_visualization: true,
                workspace_aware: true,
            },
        }
    }
}
```

## 配置读写

- **加载**：应用启动时从配置文件读取，文件不存在则使用默认值并自动创建
- **保存**：用户通过 UI 修改配置后，通过 `update_config` 命令校验并写入磁盘
- **环境变量**：`OPEN_AGENT_API_KEY` 优先级高于文件中的 `llm.api_key`
- **文件权限**：Unix 上设置为 `600`（仅所有者可读写）
