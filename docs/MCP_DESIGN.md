# MCP (Model Context Protocol) 集成设计

参考 Claude Code 的 MCP 实现，为 Open-Agent 接入外部工具服务器。

---

## 什么是 MCP

MCP 是一个开放协议，让 AI 应用通过标准化接口连接外部工具和数据源。一个 MCP server 可以暴露多个 tool（如数据库查询、API 调用、文件操作），AI 模型通过 MCP client 调用它们。

```
Open-Agent (MCP Client)
  ├─ stdio → 本地 MCP Server（如 sqlite-server）
  ├─ SSE/HTTP → 远程 MCP Server（如 Jira API）
  └─ 自动发现 tools → 注入 LLM 上下文
```

---

## 当前状态

- `FeatureFlags.mcp_support` 字段存在，默认 `false`
- 没有 MCP client、transport、或 server 管理代码
- 所有工具都是编译进二进制的手写 Rust 代码

---

## Claude Code 的 MCP 参考

### 架构

```
Config (.mcp.json)
  ↓ 加载
MCPConnectionManager
  ↓ 管理连接
MCPClient (per server)
  ↓ transport（stdio/sse/http/ws）
MCPServer process
  ↓ JSON-RPC
tools/list → tools/call
  ↓
注入 LLM 工具列表
```

### 传输层

| Transport | 场景 |
|-----------|------|
| **stdio** | 本地命令行工具（最常用）。启动子进程，通过 stdin/stdout 通信 |
| **SSE** | 远程 HTTP 服务，支持流式响应 |
| **HTTP** | 简单 HTTP 请求/响应 |
| **WebSocket** | 需要双向实时通信的场景 |

### 配置格式（`.mcp.json`）

```json
{
  "mcpServers": {
    "sqlite": {
      "command": "uvx",
      "args": ["mcp-server-sqlite", "--db-path", "data.db"]
    },
    "jira": {
      "url": "https://jira-mcp.example.com/sse",
      "headers": {
        "Authorization": "Bearer ${JIRA_TOKEN}"
      }
    }
  }
}
```

### 工具审批

MCP 工具可以配置权限：
- **allow** — 无需审批自动执行（如只读查询）
- **ask** — 每次询问用户
- **deny** — 禁止使用

通过 `.mcp.json` 的 `permissions` 字段或 allowlist 文件管理。

### 生命周期

1. 应用启动 / 用户切换项目 → 扫描配置 → 建立连接 → `tools/list` 获取工具
2. 每轮对话 → MCP 工具和内置工具一起注入 LLM 上下文
3. LLM 调用 MCP 工具 → engine 路由到对应 MCP server → `tools/call` → 返回结果
4. 应用退出 / 项目切换 → 关闭连接

---

## Open-Agent 实现方案

### 第一阶段：stdio transport + JSON-RPC

先实现最常用的 stdio 方式。SSE/HTTP 留到第二阶段。

### 新增文件

#### 1. `crates/oa-core/src/mcp/mod.rs`

MCP 模块入口，导出核心类型和 client。

#### 2. `crates/oa-core/src/mcp/types.rs`

```rust
/// MCP 服务器配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    /// stdio: 启动命令
    pub command: Option<String>,
    /// stdio: 命令参数
    #[serde(default)]
    pub args: Vec<String>,
    /// stdio: 环境变量
    #[serde(default)]
    pub env: HashMap<String, String>,
    /// SSE/HTTP: 服务器 URL
    pub url: Option<String>,
    /// HTTP 请求头
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

/// MCP 配置文件（项目根/.mcp.json 或 ~/.open-agent/mcp.json）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpConfig {
    #[serde(default)]
    pub mcpServers: HashMap<String, McpServerConfig>,
}

/// MCP Tool 定义（从 tools/list 返回）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolDef {
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

/// JSON-RPC 消息
#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    id: u64,
    method: String,
    params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: u64,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<JsonRpcError>,
}
```

#### 3. `crates/oa-core/src/mcp/client.rs`

单个 MCP server 的连接客户端：

```rust
/// MCP Client — 管理与单个 MCP server 的连接
pub struct McpClient {
    name: String,
    config: McpServerConfig,
    /// 子进程句柄（stdio transport）
    process: Option<std::process::Child>,
    /// stdin writer
    stdin: Option<BufWriter<std::process::ChildStdin>>,
    /// stdout reader
    stdout: Option<BufReader<std::process::ChildStdout>>,
    /// 从此 server 发现的工具
    tools: Vec<McpToolDef>,
    next_id: AtomicU64,
}

impl McpClient {
    /// 启动 server 进程并完成 initialize 握手
    pub async fn connect(name: &str, config: McpServerConfig) -> Result<Self> {
        // 1. spawn 子进程
        // 2. 发送 initialize 请求
        // 3. 发送 tools/list 请求
        // 4. 缓存工具列表
    }

    /// 调用工具
    pub async fn call_tool(&mut self, tool_name: &str, args: Value) -> Result<String> {
        // 发送 tools/call JSON-RPC 请求，返回结果文本
    }

    /// 发送 JSON-RPC 请求，读取响应
    fn send_request(&mut self, method: &str, params: Value) -> Result<JsonRpcResponse> {
        // 写 stdin，读 stdout，解析 JSON-RPC 响应
    }
}
```

#### 4. `crates/oa-core/src/mcp/manager.rs`

管理所有 MCP 连接：

```rust
/// MCP 连接管理器
pub struct McpManager {
    clients: HashMap<String, McpClient>,
}

impl McpManager {
    /// 从配置文件加载并连接所有 MCP server
    pub async fn from_config(config: &McpConfig) -> Result<Self> {
        let mut clients = HashMap::new();
        for (name, server_config) in &config.mcpServers {
            match McpClient::connect(name, server_config).await {
                Ok(client) => { clients.insert(name.clone(), client); }
                Err(e) => { tracing::warn!("MCP server {} 连接失败：{e}", name); }
            }
        }
        Ok(Self { clients })
    }

    /// 获取所有 MCP 工具（带 server 前缀）
    pub fn all_tools(&self) -> Vec<(String, McpToolDef)> {
        // 返回 (server_name, tool_def) 列表
        // tool 名称加 server 前缀避免冲突：sqlite__query, jira__search
    }

    /// 执行 MCP 工具
    pub async fn execute(&mut self, full_name: &str, args: Value) -> Result<String> {
        // full_name = "sqlite__query" → server="sqlite", tool="query"
        let (server, tool) = parse_full_name(full_name)?;
        let client = self.clients.get_mut(server)
            .ok_or_else(|| format!("MCP server 未连接：{server}"))?;
        client.call_tool(tool, args).await
    }
}
```

### 修改文件

#### 5. `crates/oa-core/Cargo.toml`

```toml
serde_json = "1"  # 已有
tokio = { version = "1", features = ["process"] }  # tokio::process 已有 full feature
```

不需要额外依赖。JSON-RPC 用现有 `serde_json`，进程管理用 `tokio::process`。

#### 6. `crates/oa-tauri/src/state.rs`

```rust
pub struct AppState {
    // ... 现有字段
    /// MCP 连接管理器
    pub mcp_manager: Arc<RwLock<Option<McpManager>>>,
}
```

#### 7. `crates/oa-tauri/src/commands/workspace.rs` — `set_workspace` 中加载 MCP

```rust
// 加载 MCP 配置
let mcp_config = load_mcp_config(&p);
match McpManager::from_config(&mcp_config).await {
    Ok(manager) => {
        *state.mcp_manager.write() = Some(manager);
    }
    Err(e) => {
        tracing::warn!("MCP 初始化失败：{e}");
    }
}
```

#### 8. `crates/oa-core/src/tools/mcp_tool.rs` — MCP 工具代理

```rust
/// MCP 工具代理 — 将 MCP server 的工具暴露为 Open-Agent Tool
/// 每个 MCP tool 创建一个 MCPToolProxy 实例
pub struct McpToolProxy {
    full_name: String,  // "sqlite__query"
    description: String,
    schema: Value,
}

#[async_trait]
impl Tool for McpToolProxy {
    fn name(&self) -> &'static str { /* 动态名称，用 leak 或改为 String */ }
    fn description(&self) -> &'static str { /* 同上 */ }
    fn schema(&self) -> Value { self.schema.clone() }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        // 从 ctx 获取 mcp_manager 引用，调用对应 MCP tool
        // 但 ToolContext 目前没有 mcp_manager...
    }
}
```

**设计决策**：MCP tool proxy 需要访问 `McpManager` 来执行工具调用。有两种方式：

- **方案 A**：扩展 `ToolContext` 加入 `mcp_manager: Arc<RwLock<Option<McpManager>>>`
- **方案 B**：在 engine 层拦截 `mcp__*` 前缀的工具调用（类似 `agent`、`skill`）

推荐 **方案 B**，保持 Tool trait 不变，引擎层路由：

```rust
// engine.rs pre-approval loop 中
if call.function.name.starts_with("mcp__") {
    let result = mcp_manager.execute(&call.function.name, args).await;
    // push to history, continue
}
```

但这要求 engine 持有 `mcp_manager` 引用。当前 engine 已经持有 `tool_registry`，同样可以持有 `mcp_manager`。

**方案 C**（最简）：用一个全局注册表模式，`McpManager` 存入 `AppState` 的 `Arc<RwLock<>>` 中。MCP tool 通过 `ToolContext` 的一个新字段访问。

最终选择方案 B——在 engine 构造时传入 `mcp_manager: Arc<RwLock<McpManager>>`，引擎 pre-approval loop 中拦截 `mcp__*` 前缀调用。

#### 9. `build_system_prompt` — 注入 MCP 工具

MCP 工具作为普通 tool definition 注入 LLM 上下文（通过 `ToolRegistry`），模型看到的是标准 function schema，不知道它是本地还是远程的。

### 工具命名规则

MCP 工具加 server 名前缀避免冲突：

```
内置: read_file, grep, bash, ...
MCP:  sqlite__query, sqlite__list_tables, jira__search_issues
```

`__` 是分隔符，因为 server name 是 kebab-case，不会含下划线。

### 配置加载

加载顺序（后者覆盖前者）：

1. 项目级：`{workspace}/.mcp.json`
2. 用户级：`~/.open-agent/mcp.json`

```rust
fn load_mcp_config(workspace: &Path) -> McpConfig {
    let mut config = McpConfig::default();

    // 用户级
    if let Some(home) = dirs::home_dir() {
        if let Ok(c) = read_mcp_json(&home.join(".open-agent/mcp.json")) {
            config.mcpServers.extend(c.mcpServers);
        }
    }

    // 项目级（覆盖）
    if let Ok(c) = read_mcp_json(&workspace.join(".mcp.json")) {
        config.mcpServers.extend(c.mcpServers);
    }

    config
}
```

---

## 实施步骤（6 个 commit）

### Commit 1: MCP types + JSON-RPC
- `crates/oa-core/src/mcp/types.rs` — 配置、消息、工具定义类型
- `crates/oa-core/src/mcp/mod.rs` — 模块入口

### Commit 2: MCP stdio client
- `crates/oa-core/src/mcp/client.rs` — 进程管理、initialize 握手、tools/list、tools/call
- 仅 stdio transport

### Commit 3: MCP manager + 配置加载
- `crates/oa-core/src/mcp/manager.rs` — 多 server 管理、工具名解析
- `load_mcp_config()` 函数
- `AppState` 新增 `mcp_manager`

### Commit 4: Engine 层 MCP 工具路由
- `AgentEngine` 新增 `mcp_manager` 字段
- pre-approval loop 中拦截 `mcp__*` 前缀调用
- MCP 工具注入 ToolRegistry（带 server 前缀）

### Commit 5: MCP 权限控制
- `.mcp.json` 支持 `permissions` 字段
- allow/ask/deny 三种模式
- 首次调用时根据权限决定是否弹审批

### Commit 6: SSE/HTTP transport（可选）
- `McpClient` 支持 URL-based connection
- SSE 流式响应解析

---

## 验证

1. 安装一个测试 MCP server（如 `mcp-server-sqlite`）
2. 在项目根创建 `.mcp.json`
3. 启动应用，打开项目
4. 发送消息「列出数据库中所有表」→ 模型看到 `sqlite__list_tables` 工具 → 调用 → 返回表列表
5. 发送消息「查询 users 表的前 10 行」→ 模型调用 `sqlite__query` → 返回数据
