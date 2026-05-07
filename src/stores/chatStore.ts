/**
 * 对话状态管理（Zustand）。
 * 管理对话列表、活跃对话、消息、生成状态和流式缓冲区。
 * 思考内容作为 thinking 角色消息内联在消息数组中，无需额外全局状态。
 */

import { create } from "zustand";
import type { ConversationSummary, Message, AgentState, ContextStats } from "../types/chat";

interface ChatState {
  conversations: ConversationSummary[];
  activeId: string | null;
  messages: Message[];
  isGenerating: boolean;
  agentState: AgentState;
  streamBuffer: string;
  workspacePath: string | null;
  lastUsage: ContextStats | null;
  activeModelName: string;
  activeAgentName: string;
  isCompacting: boolean;
  permissionMode: "auto" | "edit";
  theme: "light" | "dark" | "system";

  setConversations: (conversations: ConversationSummary[]) => void;
  setActiveId: (id: string | null) => void;
  setMessages: (messages: Message[]) => void;
  setIsGenerating: (isGenerating: boolean) => void;
  setAgentState: (state: AgentState) => void;
  setStreamBuffer: (buffer: string) => void;
  appendToken: (delta: string) => void;
  appendMessage: (message: Message) => void;
  updateMessage: (id: string, updates: Partial<Message>) => void;
  setLastUsage: (stats: ContextStats | null) => void;
  setActiveModelName: (name: string) => void;
  setActiveAgentName: (name: string) => void;
  setIsCompacting: (v: boolean) => void;
  setPermissionMode: (mode: "auto" | "edit") => void;
  setWorkspacePath: (path: string | null) => void;
  setTheme: (theme: "light" | "dark" | "system") => void;
}

export const useChatStore = create<ChatState>((set) => ({
  conversations: [],
  activeId: null,
  messages: [],
  isGenerating: false,
  agentState: "idle",
  streamBuffer: "",
  workspacePath: null,
  lastUsage: null,
  activeModelName: "deepseek-chat",
  activeAgentName: "编程助手",
  isCompacting: false,
  permissionMode: "edit",
  theme: (localStorage.getItem("theme") as "light" | "dark" | "system") || "light",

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

  setLastUsage: (usage) => set({ lastUsage: usage }),

  setActiveModelName: (name) => set({ activeModelName: name }),
  setActiveAgentName: (name) => set({ activeAgentName: name }),

  setIsCompacting: (isCompacting) => set({ isCompacting }),

  setPermissionMode: (permissionMode) => set({ permissionMode }),

  setWorkspacePath: (workspacePath) => set({ workspacePath }),

  setTheme: (theme) => {
    localStorage.setItem("theme", theme);
    set({ theme });
  },
}));
