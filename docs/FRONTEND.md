# Open-Agent 前端文档

## 组件树

```
<App>
  <AppShell>
    {/* 左侧边栏 */}
    <Sidebar>
      <NewConversationButton />        {/* "+ 新建对话" 按钮 */}
      <ConversationList>
        <ConversationItem />           {/* 标题、日期、删除按钮 */}
        <ConversationItem />
        ...
      </ConversationList>
      <div className="spacer" />
      <SettingsButton />               {/* 打开设置面板 */}
      <ProjectToggle />                {/* 打开项目侧边栏 */}
    </Sidebar>

    {/* 主内容区 */}
    <main>
      {isConversationActive ? (
        <ChatView>
          <MessageList>
            <MessageBubble role="user">
              <UserMessage content={...} />
            </MessageBubble>
            <MessageBubble role="assistant">
              <AssistantMessage>
                <TextContent content={...} />
                {toolCalls.map(tc =>
                  <ToolCallCard
                    toolName={tc.name}
                    args={tc.args}
                    status={tc.status}    {/* pending | running | success | error */}
                    result={tc.result}
                  />
                )}
              </AssistantMessage>
            </MessageBubble>
            <MessageBubble role="tool">
              <ToolResultCard result={...} />
            </MessageBubble>
            {isGenerating && (
              <MessageBubble role="assistant">
                <StreamingMessage tokens={streamBuffer} />
              </MessageBubble>
            )}
          </MessageList>
          <ChatInput>
            <textarea autoResize />
            <SendButton />
            {isGenerating && <CancelButton />}
          </ChatInput>
        </ChatView>
      ) : (
        <EmptyState />
      )}
    </main>

    {/* 状态栏 */}
    <StatusBar>
      <AgentStateIndicator state={agentState} />
      <TokenCount current={n} max={m} />
      <ModelName label="deepseek-chat" />
    </StatusBar>
  </AppShell>

  {/* 覆盖层 */}
  <SettingsPanel isOpen>
    <ApiKeyInput />
    <ModelSelector />
    <TemperatureSlider />
    <SystemPromptEditor />
    <FeatureFlagToggles />
  </SettingsPanel>

  <ProjectSidebar isOpen>
    <GitStatusPanel changes={...} />
    <FileTree root={...} />
  </ProjectSidebar>

  <DeleteDialog />
</App>
```

## 状态管理（Zustand Stores）

### chatStore

```typescript
interface ChatState {
  // 状态
  conversations: ConversationSummary[];
  activeId: string | null;
  messages: Message[];
  isGenerating: boolean;
  agentState: AgentState;
  streamBuffer: string;

  // 操作
  sendMessage: (content: string) => Promise<void>;
  cancel: () => Promise<void>;
  switchConversation: (id: string) => void;
  deleteConversation: (id: string) => Promise<void>;
  newConversation: () => string;
  appendToken: (delta: string) => void;
  appendToolCall: (call: ToolCallInfo) => void;
}
```

### configStore

```typescript
interface ConfigState {
  // 状态
  config: AppConfig | null;
  isLoading: boolean;
  isSaving: boolean;
  error: string | null;

  // 操作
  loadConfig: () => Promise<void>;
  updateConfig: (config: AppConfig) => Promise<void>;
  resetDefaults: () => void;
}
```

### projectStore

```typescript
interface ProjectState {
  // 状态
  projectContext: ProjectContext | null;
  gitStatus: GitStatus | null;
  isLoading: boolean;

  // 操作
  loadProject: (path: string) => Promise<void>;
  refreshGitStatus: () => Promise<void>;
}
```

## Hooks

### useChat

```typescript
function useChat(): {
  messages: Message[];
  sendMessage: (content: string) => Promise<void>;
  cancel: () => Promise<void>;
  isGenerating: boolean;
  agentState: AgentState;
}
```

**内部机制**：
1. 组件挂载时注册 Tauri 事件监听器
2. `sendMessage` 调用 `invoke('send_message', { conversation_id, message })`
3. 监听 `agent:token`、`agent:tool_call`、`agent:tool_result`、`agent:message`、`agent:done`、`agent:error` 事件
4. 根据事件更新 `chatStore` 中的状态
5. 组件卸载时注销事件监听器

### useConfig

```typescript
function useConfig(): {
  config: AppConfig | null;
  updateConfig: (config: AppConfig) => Promise<void>;
  isLoading: boolean;
  error: string | null;
}
```

### useProject

```typescript
function useProject(path: string): {
  project: ProjectContext | null;
  gitStatus: GitStatus | null;
  refresh: () => Promise<void>;
  isLoading: boolean;
}
```

### useTauriEvent

```typescript
function useTauriEvent<T>(event: string, handler: (payload: T) => void): void
```

通用的 Tauri 事件监听 Hook，在组件卸载时自动 `unlisten`。

## Tauri IPC 命令接口

### 对话命令

```typescript
// 发送消息（核心命令，启动 Agent 循环）
invoke('send_message', {
  conversationId?: string,   // 可选，不传则创建新对话
  message: string,
}): Promise<{ conversationId: string }>

// 取消生成
invoke('cancel_generation'): Promise<void>

// 获取对话历史
invoke('get_conversation_history', {
  conversationId: string,
}): Promise<MessageDTO[]>

// 列出所有对话
invoke('list_conversations'): Promise<ConversationSummary[]>

// 删除对话
invoke('delete_conversation', { conversationId: string }): Promise<void>

// 创建新对话
invoke('new_conversation'): Promise<{ conversationId: string }>
```

### 配置命令

```typescript
// 获取配置
invoke('get_config'): Promise<AppConfig>

// 更新配置（校验并持久化）
invoke('update_config', { config: AppConfig }): Promise<void>
```

### 项目命令

```typescript
// 获取项目上下文
invoke('get_project_context', { path: string }): Promise<ProjectContext>

// 获取 Git 状态
invoke('get_git_status', { path: string }): Promise<GitStatus>
```

### 工具命令

```typescript
// 列出可用工具
invoke('list_available_tools'): Promise<ToolDefinition[]>

// 直接执行工具（调试用）
invoke('execute_tool', { name: string, args: Record<string, unknown> }): Promise<ToolOutput>
```

### 系统命令

```typescript
// 获取系统信息
invoke('get_system_info'): Promise<{ os: string; arch: string; version: string }>
```

## 事件负载类型

```typescript
// Agent 进入思考状态
interface AgentThinkingEvent {
  request_id: string;
  message_count: number;
  tool_count: number;
}

// 流式 Token
interface AgentTokenEvent {
  delta: string;
  index: number;
}

// 工具调用发起
interface AgentToolCallEvent {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
}

// 工具执行完成
interface AgentToolResultEvent {
  name: string;
  content: string;
  is_error: boolean;
  duration_ms: number;
}

// 助手完整消息
interface AgentMessageEvent {
  role: 'assistant';
  content: string;
  tool_calls?: ToolCallInfo[];
  usage: TokenUsage | null;
}

// 生成完成
interface AgentDoneEvent {
  conversation_id: string;
  usage: TokenUsage;
}

// 错误
interface AgentErrorEvent {
  message: string;
  code: string;          // "rate_limited" | "context_overflow" | "tool_error" | ...
  recoverable: boolean;
}
```

## 流式输出 UX

LLM 返回的文本 token 逐字显示在 UI 中：

1. 后端通过 `agent:token` 事件逐个推送 token
2. 前端将 token 追加到 `streamBuffer` 字符串
3. `StreamingMessage` 组件实时渲染缓冲区内容（使用 Markdown 渲染）
4. 当 `agent:done` 事件到达时，将 `streamBuffer` 转为正式的 `AssistantMessage`
5. 中间的 `ToolCallCard` 插入到消息流中对应位置

## 样式方案

使用 Tailwind CSS 实现样式：

- **布局**：CSS Grid 三栏布局（侧边栏 / 主内容 / 状态栏）
- **主题**：CSS 变量 + Tailwind 的 `dark:` 修饰符
- **响应式**：侧边栏在小屏幕上可折叠
- **消息气泡**：用户和助手使用不同的背景色区分
- **工具调用卡片**：可展开的设计，默认折叠参数和结果
