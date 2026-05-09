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
  /** 工具执行状态（仅在 role=tool 时有效） */
  toolStatus?: "running" | "success" | "error";
  /** 模型过渡文本（工具调用前的意图描述），每组工具的第一条 tool 消息携带 */
  intent?: string;
  /** 原始工具名称（如 read_file, write_file），用于结构化展示 */
  toolName?: string;
  /** 工具操作目标（文件路径或命令），用于结构化展示 */
  toolTarget?: string;
  /** 工具执行耗时（毫秒） */
  toolDurationMs?: number;
  /** 工具执行失败时的错误详情 */
  toolErrorContent?: string;
}

/** 对话摘要 */
export interface ConversationSummary {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  messageCount: number;
}

/** 对话 */
export interface Conversation {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  messages: Message[];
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
}

/** 工具审批请求 */
export interface ApprovalRequest {
  tool: string;
  args: Record<string, unknown>;
  diff?: {
    original: string;
    new: string;
  };
}

/** 上下文文件（Context Radar 用） */
export interface ContextFile {
  path: string;
  tokens?: number;
}
