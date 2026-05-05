# Open-Agent 对话管理文档

## 消息类型

```rust
/// 对话中的消息
#[derive(Debug, Clone)]
pub enum Message {
    /// 用户发送的消息
    User {
        content: String,
    },
    /// 助手回复（可能包含文本和工具调用）
    Assistant {
        content: Option<String>,       // 纯文本内容（若只有工具调用则为 None）
        tool_calls: Vec<ToolCall>,     // 工具调用列表
    },
    /// 工具执行结果
    Tool {
        tool_call_id: String,          // 对应 LLM 返回的 tool_call.id
        content: String,               // 工具输出内容
        is_error: bool,                // 工具是否执行失败
    },
}
```

## 消息到 OpenAI 格式的转换

```
Message::User { content }      →  { role: "user", content }
Message::Assistant { content,  →  { role: "assistant", content,
    tool_calls }                     tool_calls, ... }
Message::Tool { tool_call_id,  →  { role: "tool", tool_call_id,
    content }                        content }
```

系统提示词作为 `role: "system"` 的消息单独插入到对话开头。

## 对话结构

```rust
#[derive(Debug, Clone)]
pub struct Conversation {
    /// 唯一标识符（UUID v4）
    pub id: Uuid,
    /// 对话标题（由首条用户消息自动生成）
    pub title: String,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 最后更新时间
    pub updated_at: DateTime<Utc>,
    /// 消息列表
    pub messages: Vec<Message>,
    /// 元数据
    pub metadata: ConversationMetadata,
}

#[derive(Debug, Clone, Default)]
pub struct ConversationMetadata {
    /// 总 token 用量
    pub total_tokens: u64,
    /// 消息数量
    pub message_count: u32,
    /// 使用的模型
    pub model: String,
    /// 工作目录
    pub working_directory: Option<String>,
}
```

## 上下文窗口管理

### Token 计数

使用 `tiktoken-rs`（cl100k_base 编码）统计消息的 token 数：
- 每条消息的 `content` 字段
- `tool_calls` 中的函数名和参数
- 工具返回的 `content`
- 系统提示词

不精确计入 token 计数的项目：
- 工具 schema 定义（每次请求都会发送，但 token 数相对稳定）
- 消息的 role 标签（占 token 极少）

### 压缩触发

当对话历史的总 token 数接近 `context.window_size`（默认 64000）时触发压缩。

### 压缩策略

#### 策略一：Summary（摘要）

对最旧的 N 条消息调用 LLM 生成摘要文本，替换原始消息：

```
原始: [系统提示词] [msg1] [msg2] [msg3] [msg4] [msg5] [msg6] [msg7] [msg8]
                         ↑── 需要压缩的部分 ──↑  ↑── 保留部分 ──↑

压缩后: [系统提示词] [摘要: "用户在调试 Rust 编译错误..."] [msg6] [msg7] [msg8]
```

- 系统提示词始终保留
- 工具结果始终保留（工具结果对 LLM 推理至关重要）
- `keep_recent_messages`（默认 20）条最近消息保留

#### 策略二：DropOldest（丢弃最旧）

直接删除最旧的消息，保留系统提示词、工具结果和最近的 N 条消息：

```
原始: [系统提示词] [msg1] [msg2] [tool_result_1] [msg3] [tool_result_2] [msg4] [msg5]
                         ↑── 删除 ──↑         保留          ↑── 保留 ──↑

压缩后: [系统提示词] [tool_result_1] [msg3] [tool_result_2] [msg4] [msg5]
```

### 安全上限

25 轮工具调用上限：每条用户消息最多触发 25 次工具调用（可通过 `agent.max_tool_rounds` 配置）。超过上限后强制结束循环并返回当前结果。

## 对话持久化

### 存储格式

每个对话保存为一个 JSON 文件：

```
~/.local/share/open-agent/conversations/
├── index.json                          # 对话索引
├── a1b2c3d4-...json                    # 对话数据
├── e5f6g7h8-...json
└── ...
```

### `index.json` 格式

```json
[
  {
    "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
    "title": "Rust 编译错误调试",
    "created_at": "2026-05-04T12:00:00Z",
    "updated_at": "2026-05-04T12:30:00Z",
    "message_count": 15
  }
]
```

### 对话文件格式

```json
{
  "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "title": "Rust 编译错误调试",
  "created_at": "2026-05-04T12:00:00Z",
  "updated_at": "2026-05-04T12:30:00Z",
  "messages": [
    {
      "type": "User",
      "content": "我的代码报错了，帮我看看"
    },
    {
      "type": "Assistant",
      "content": "让我看看你的代码...",
      "tool_calls": [
        {
          "id": "call_abc",
          "function": {
            "name": "read_file",
            "arguments": "{\"path\": \"src/main.rs\"}"
          }
        }
      ]
    },
    {
      "type": "Tool",
      "tool_call_id": "call_abc",
      "content": "1 | fn main() { ..."
    }
  ],
  "metadata": {
    "total_tokens": 3500,
    "model": "deepseek-chat",
    "working_directory": "/home/user/projects/my-app"
  }
}
```

### 存储操作

- **加载**：启动时读取 `index.json` 构建对话列表
- **保存**：每次对话更新后异步写入对应的 JSON 文件 + 更新索引
- **删除**：删除 JSON 文件并从索引中移除
- **延迟加载**：对话内容在用户点击时才从文件加载到内存

## 对话标题生成

使用 LLM 根据首条用户消息自动生成简短标题（不超过 30 字）：

```
用户: "我的 Rust 代码编译报错了，提示 borrow checker 问题，帮我看看"
      ↓ LLM 生成标题
标题: "Rust Borrow Checker 调试"
```

## 内存存储

运行时使用 `ConversationStore` 管理活跃对话：

```rust
pub struct ConversationStore {
    /// 所有已加载的对话
    conversations: HashMap<Uuid, Conversation>,
    /// 存储目录
    data_dir: PathBuf,
}

impl ConversationStore {
    pub fn new(data_dir: PathBuf) -> Self;
    pub fn create(&mut self) -> Conversation;
    pub fn append_message(&mut self, conv_id: Uuid, msg: Message);
    pub fn get(&self, conv_id: Uuid) -> Option<&Conversation>;
    pub fn delete(&mut self, conv_id: Uuid) -> Result<()>;
    pub fn list_summaries(&self) -> Vec<ConversationSummary>;
}
```
