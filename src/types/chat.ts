/**
 * 对话相关类型定义。
 */

/** 消息角色 */
export type Role = "system" | "user" | "assistant" | "tool" | "thinking";

/** Agent 运行状态 */
export type AgentState =
  | "idle"
  | "thinking"
  | "executing"
  | "executing_tool"
  | "responding"
  | "done"
  | "error";

/** 工具调用信息（前端展示用） */
export interface ToolCallInfo {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
  status: "pending" | "running" | "success" | "error";
  result?: string;
}

/** 子 Agent 工具条目（嵌套在 agent 卡片内展示） */
export interface SubAgentTool {
  id: string;
  name: string;
  target: string;
  status: "running" | "success" | "error";
  durationMs?: number;
}

export interface ContextFileEntry {
  path: string;
  token_estimate: number;
  status: "read" | "modified" | "created";
}

export interface ActivityEntry {
  id: string;
  type: "tool_call" | "tool_result" | "approval";
  tool: string;
  target: string;
  timestamp: number;
  status: "pending" | "running" | "success" | "error" | "approved" | "denied";
  durationMs?: number;
  isError?: boolean;
  riskLevel?: CommandRisk["level"];
}

export interface FileChangeRecord {
  path: string;
  original: string;
  modified: string;
  original_truncated?: boolean;
  modified_truncated?: boolean;
  added_lines: number;
  removed_lines: number;
  tool_call_id: string;
  tool_name: string;
  timestamp: string;
}

/** 消息（前端展示用） */
export interface Message {
  id: string;
  role: Role;
  content: string;
  toolCalls?: ToolCallInfo[];
  toolCallId?: string;
  isError?: boolean;
  timestamp: number;
  /** thinking 消息的思考耗时（毫秒），仅在 role=thinking 且思考完成时设置 */
  thinkingDurationMs?: number;
  /** 助手消息中的思考内容（DeepSeek reasoning，从历史恢复） */
  reasoningContent?: string;
  /** 工具执行状态（仅在 role=tool 时有效） */
  toolStatus?: "running" | "success" | "error";
  /** 原始工具名称（如 read_file, write_file），用于结构化展示 */
  toolName?: string;
  /** 工具操作目标（文件路径或命令），用于结构化展示 */
  toolTarget?: string;
  /** 工具执行耗时（毫秒） */
  toolDurationMs?: number;
  /** 工具执行失败时的错误详情 */
  toolErrorContent?: string;
  /** 子 Agent 内部工具调用（仅在 toolName=agent 时有效） */
  subAgentTools?: SubAgentTool[];
  /** 本轮助手实际应用的文件改动 */
  fileChanges?: FileChangeRecord[];
}

/** 对话摘要 */
export interface ConversationSummary {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  messageCount: number;
}

/** Token 用量（字段名匹配 Rust serde 的 snake_case 序列化） */
export interface TokenUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

/** 上下文统计（后端计算后推送到前端） */
export interface ContextStats {
  usage: TokenUsage;
  contextTokens: number;
  contextWindow: number;
  breakdown: {
    systemPrompt: number;
    tools: number;
    messages: number;
  };
  metrics?: {
    toolSuccessCount: number;
    toolErrorCount: number;
    compactionCount: number;
    errorType?: string | null;
  };
}

/** 工具审批请求 */
export interface CommandRisk {
  level: "low" | "medium" | "high";
  strategy: "allow" | "ask" | "deny";
  reasons: string[];
}

export interface ApprovalRequest {
  tool: string;
  args: Record<string, unknown> & { risk?: CommandRisk };
  diff?: {
    original: string;
    new: string;
  };
}

/** 任务项（Tasks 面板用） */
export interface Task {
  id: string;
  title: string;
  status: string;
  created_at: string;
  relatedToolCallId?: string;
  updatedAt?: number;
}
