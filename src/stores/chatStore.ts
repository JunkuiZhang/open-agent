/**
 * 对话状态管理（Zustand）。
 * 管理对话列表、活跃对话、消息、生成状态和流式缓冲区。
 */

import { create } from "zustand";
import type { ConversationSummary, Message, AgentState } from "../types/chat";

interface ChatState {
  // 状态
  conversations: ConversationSummary[];
  activeId: string | null;
  messages: Message[];
  isGenerating: boolean;
  agentState: AgentState;
  streamBuffer: string;
  reasoningBuffer: string;
  reasoningStartTime: number | null;
  reasoningEndTime: number | null;
  workspacePath: string | null;

  // 操作
  setConversations: (conversations: ConversationSummary[]) => void;
  setActiveId: (id: string | null) => void;
  setMessages: (messages: Message[]) => void;
  setIsGenerating: (isGenerating: boolean) => void;
  setAgentState: (state: AgentState) => void;
  setStreamBuffer: (buffer: string) => void;
  appendToken: (delta: string) => void;
  appendMessage: (message: Message) => void;
  updateMessage: (id: string, updates: Partial<Message>) => void;
  appendReasoning: (delta: string) => void;
  setReasoningStartTime: (time: number | null) => void;
  clearReasoning: () => void;
  freezeReasoningTime: () => void;
  setWorkspacePath: (path: string | null) => void;
}

export const useChatStore = create<ChatState>((set) => ({
  conversations: [],
  activeId: null,
  messages: [],
  isGenerating: false,
  agentState: "idle",
  streamBuffer: "",
  reasoningBuffer: "",
  reasoningStartTime: null,
  reasoningEndTime: null,
  workspacePath: null,

  setConversations: (conversations) => set({ conversations }),
  setActiveId: (activeId) => set({ activeId }),
  setMessages: (messages) => set({ messages }),
  setIsGenerating: (isGenerating) => set({ isGenerating }),
  setAgentState: (agentState) => set({ agentState }),
  setStreamBuffer: (streamBuffer) => set({ streamBuffer }),

  appendToken: (delta) =>
    set((state) => ({ streamBuffer: state.streamBuffer + delta })),

  appendMessage: (message) =>
    set((state) => ({ messages: [...state.messages, message] })),

  updateMessage: (id, updates) =>
    set((state) => ({
      messages: state.messages.map((m) => (m.id === id ? { ...m, ...updates } : m)),
    })),

  appendReasoning: (delta) =>
    set((state) => ({ reasoningBuffer: state.reasoningBuffer + delta })),

  setReasoningStartTime: (time) => set({ reasoningStartTime: time }),

  clearReasoning: () => set({ reasoningBuffer: "", reasoningStartTime: null, reasoningEndTime: null }),

  freezeReasoningTime: () => set({ reasoningEndTime: Date.now() }),

  setWorkspacePath: (workspacePath) => set({ workspacePath }),
}));
