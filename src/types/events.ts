/**
 * Tauri 事件负载类型定义。
 */

import type { ContextFileEntry, FileChangeRecord, TokenUsage, ToolCallInfo } from "./chat";

/** 流式 Token 事件 */
export interface AgentTokenEvent {
  delta: string;
  index: number;
}

/** 工具调用事件 */
export interface AgentToolCallEvent {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
}

/** 工具结果事件 */
export interface AgentToolResultEvent {
  id: string;
  name: string;
  content: string;
  isError: boolean;
  durationMs: number;
}

/** 助手消息事件 */
export interface AgentMessageEvent {
  role: "assistant";
  content: string;
  toolCalls?: ToolCallInfo[];
  fileChanges?: FileChangeRecord[];
  usage: TokenUsage | null;
}

/** 生成完成事件 */
export interface AgentDoneEvent {
  conversationId: string;
  usage: TokenUsage;
  contextTokens: number;
  contextWindow: number;
  breakdown: {
    systemPrompt: number;
    tools: number;
    messages: number;
  };
  metrics: {
    toolSuccessCount: number;
    toolErrorCount: number;
    compactionCount: number;
    errorType?: string | null;
  };
}

/** 错误事件 */
export interface AgentErrorEvent {
  message: string;
  code: string;
  recoverable: boolean;
}

/** 子 Agent 启动事件 */
export interface SubAgentStartedEvent {
  id: string;
  description: string;
  agentType: string;
}

/** 子 Agent 完成事件 */
export interface SubAgentCompletedEvent {
  id: string;
  output?: string;
  toolCalls: number;
  elapsedMs: number;
}

/** 子 Agent 内部事件 */
export interface SubAgentEventPayload {
  subAgentId: string;
  kind: "tool_call" | "tool_result";
  id: string;
  name: string;
  arguments?: Record<string, unknown>;
  isError?: boolean;
  durationMs?: number;
}

export interface ContextUpdatedEvent {
  files: ContextFileEntry[];
}
