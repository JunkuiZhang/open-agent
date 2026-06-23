# Open-Agent 工具协议文档

## 概述

Open-Agent 使用 DeepSeek API 支持的 **OpenAI function-calling 兼容格式**作为工具协议。当前项目只围绕 DeepSeek / DeepSeek-compatible endpoint 做稳定性和测试保障，不把多 provider 作为近期目标。

## 在线格式

### 工具定义（发送给 LLM 的请求中）

在 LLM 请求中，通过 `tools` 字段传递可用工具列表：

```json
{
  "model": "deepseek-chat",
  "messages": [...],
  "tools": [
    {
      "type": "function",
      "function": {
        "name": "read_file",
        "description": "读取指定路径的文件内容",
        "parameters": {
          "type": "object",
          "properties": {
            "path": {
              "type": "string",
              "description": "文件的绝对路径"
            },
            "offset": {
              "type": "integer",
              "description": "起始行号（从 0 开始）",
              "default": 0
            },
            "limit": {
              "type": "integer",
              "description": "读取行数",
              "default": 100
            }
          },
          "required": ["path"]
        }
      }
    }
  ]
}
```

### 工具调用（LLM 响应中收到）

LLM 返回的响应中可能包含 `tool_calls` 数组：

```json
{
  "role": "assistant",
  "content": "让我读取这个文件看看...",
  "tool_calls": [
    {
      "id": "call_abc123",
      "type": "function",
      "function": {
        "name": "read_file",
        "arguments": "{\"path\": \"/home/user/project/src/main.rs\"}"
      }
    }
  ]
}
```

- `content` 可能为 null（LLM 仅返回工具调用）或包含思考过程文本
- `arguments` 是 JSON 字符串，需要解析
- 可能有多个 `tool_calls`（LLM 可以同时请求多个工具）

### 工具结果（反馈给 LLM）

执行工具后，将结果作为 `role: "tool"` 的消息追加到对话中：

```json
{
  "role": "tool",
  "tool_call_id": "call_abc123",
  "content": "1 | fn main() {\n2 |     println!(\"Hello, world!\");\n3 | }"
}
```

注意：
- `tool_call_id` 必须与 LLM 返回的 `id` 匹配
- `content` 是纯文本字符串
- 可以将错误信息也放在 `content` 中，标记 `"is_error": true`（如果 API 支持）

## Rust 定义

### `Tool` trait

```rust
use async_trait::async_trait;
use serde_json::Value;

/// 工具执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolOutput {
    /// 文本结果（或错误信息）
    pub content: String,
    /// 工具是否执行失败
    pub is_error: bool,
}

/// 工具定义（用于发送给 LLM）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub type_: String,           // 始终为 "function"
    pub function: ToolFunctionDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,       // JSON Schema
}

/// 所有工具必须实现此 trait
#[async_trait]
pub trait Tool: Send + Sync {
    /// 工具唯一名称（function-calling 中使用）
    fn name(&self) -> &'static str;

    /// 给 LLM 阅读的工具描述
    fn description(&self) -> &'static str;

    /// 参数 JSON Schema（OpenAI parameters 字段）
    fn schema(&self) -> Value;

    /// 执行工具，传入运行时上下文和已解析的 JSON 参数
    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput;

    /// 是否为只读工具。Edit 模式下只读工具可自动执行。
    fn is_read_only(&self) -> bool { false }

    /// 是否为文件写入工具。Edit 模式下会触发 dry-run diff 审批。
    fn is_file_writer(&self) -> bool { false }

    /// 工具结果最大字符数，超出后由 SnipLayer 截断。
    fn max_result_size_chars(&self) -> usize { 100_000 }

    /// 转换为 ToolDefinition 供 API 请求使用
    fn to_definition(&self) -> ToolDefinition {
        ToolDefinition {
            type_: "function".into(),
            function: ToolFunctionDef {
                name: self.name().to_string(),
                description: self.description().to_string(),
                parameters: self.schema(),
            },
        }
    }
}
```

### `ToolRegistry`

```rust
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
    metadata: HashMap<String, ToolMetadata>,
}

impl ToolRegistry {
    /// 创建空的工具注册表
    pub fn new() -> Self;

    /// 注册一个工具
    pub fn register<T: Tool + 'static>(&mut self, tool: T);

    /// 按名称获取工具
    pub fn get(&self, name: &str) -> Option<&dyn Tool>;

    /// 获取所有工具定义（用于发送给 LLM）
    pub fn all_definitions(&self) -> Vec<ToolDefinition>;

    /// 执行指定工具
    pub async fn execute(&self, name: &str, ctx: ToolContext, args: Value) -> ToolOutput;
}
```

## 初始工具集

### `read_file` — 读取文件

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `path` | string | 是 | 文件绝对路径 |
| `offset` | integer | 否 | 起始行号（0 开始），默认 0 |
| `limit` | integer | 否 | 读取行数，默认 100 |

返回：文件内容（带行号的文本）

### `write_file` — 写入文件

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `path` | string | 是 | 文件绝对路径 |
| `content` | string | 是 | 要写入的内容 |

返回：成功确认或错误信息

### `edit_file` — 编辑文件

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `path` | string | 是 | 文件绝对路径 |
| `old_string` | string | 是 | 要替换的旧文本 |
| `new_string` | string | 是 | 替换后的新文本 |

返回：替换结果（成功/失败，找到几处）

### `list_dir` — 列出目录

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `path` | string | 是 | 目录绝对路径 |
| `depth` | integer | 否 | 递归深度，默认 1 |

返回：目录条目列表（名称、类型、大小、修改时间）

### `bash` — 执行 Shell 命令

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `command` | string | 是 | 要执行的 shell 命令 |
| `timeout` | integer | 否 | 超时时间（毫秒），默认 30000 |

返回：stdout、stderr、退出码

### `grep` — 代码搜索

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `pattern` | string | 是 | 搜索模式（正则表达式） |
| `path` | string | 否 | 搜索目录，默认项目根目录 |
| `glob` | string | 否 | 文件过滤（如 `*.rs`） |

返回：匹配列表（文件路径、行号、匹配行内容）

### `glob` — 文件模式匹配

| 参数 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `pattern` | string | 是 | Glob 模式（如 `src/**/*.rs`） |
| `root` | string | 否 | 搜索根目录，默认项目根目录 |

返回：匹配的文件路径列表

### `get_project_context` — 获取项目上下文

无参数。

返回：项目文件树、Git 状态、构建配置信息

## 工具执行流程

```
1. LLM 返回 tool_calls
   │
2. 解析每个 tool_call
   ├── 校验工具名称（是否在 ToolRegistry 中）
   ├── 解析 arguments（JSON → Value）
   └── 调用 tool.call(args)
   │
3. 收集所有 ToolOutput
   │
4. 构造 "tool" 角色消息
   ├── role: "tool"
   ├── tool_call_id: 与 LLM 的 id 匹配
   └── content: ToolOutput.content
   │
5. 追加到对话历史
   │
6. 检查上下文窗口用量
   ├── 未超限 → 继续循环（回到步骤 1 发请求）
   └── 超限 → 压缩历史 → 继续循环
```

## 安全性

### 路径校验

所有文件操作工具必须验证路径在允许的范围内：

- 拒绝包含 `..` 的路径（防目录穿越）
- 使用 `std::fs::canonicalize` 解析真实路径
- 验证真实路径在项目目录或明确允许的目录下

### 命令执行安全

`bash` 工具的安全措施：

- 可配置允许/禁止的命令列表
- 默认超时 30 秒
- 子进程不继承父进程环境变量
- 可选：首次执行前需要用户确认

### 结果截断

工具结果超过 ~4000 字符时进行截断：

```
... [结果在 4000 字符处截断，完整长度 12560 字符] ...
```

LLM 可以通过后续 `read_file` 调用获取完整内容。

## 可扩展性

### 添加新工具

1. 创建实现了 `Tool` trait 的结构体
2. 在 `ToolRegistry` 中注册
3. 无需修改 Agent 引擎或其他代码

```rust
// 步骤 1: 实现 Tool trait
pub struct MyNewTool;

#[async_trait]
impl Tool for MyNewTool {
    fn name(&self) -> &'static str { "my_new_tool" }
    fn description(&self) -> &'static str { "我的新工具描述" }
    fn schema(&self) -> Value { /* ... */ }
    async fn call(&self, args: Value) -> ToolOutput { /* ... */ }
}

// 步骤 2: 注册
registry.register(MyNewTool);
```

### 未来：MCP 集成

MCP（模型上下文协议）支持规划：

- 当 `feature_flags.mcp_support` 启用时
- `McpProvider` trait 允许从 MCP 服务器加载额外工具
- 工具注册表合并本地工具和 MCP 工具
- MCP 工具在运行时通过子进程通信
