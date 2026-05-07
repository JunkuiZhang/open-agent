/**
 * Tauri 事件负载类型定义。
 */

import type { TokenUsage, ToolCallInfo } from "./chat";

/** 思考状态事件 */
export interface AgentThinkingEvent {
  requestId: string;
  messageCount: number;
  toolCount: number;
}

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
}

/** 错误事件 */
export interface AgentErrorEvent {
  message: string;
  code: string;
  recoverable: boolean;
}
