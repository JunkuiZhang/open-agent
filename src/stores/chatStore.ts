/**
 * 对话状态管理（Zustand）。
 * 管理对话列表、活跃对话、消息、生成状态和流式缓冲区。
 * 思考内容作为 thinking 角色消息内联在消息数组中，无需额外全局状态。
 */

import { create } from "zustand";
import type { ConversationSummary, Message, AgentState, ContextStats, ContextFile, ApprovalRequest } from "../types/chat";

/** 浅层比较两个 record 的键值对，替代不可靠的 JSON.stringify */
function shallowEqual(a: Record<string, unknown>, b: Record<string, unknown>): boolean {
  const aKeys = Object.keys(a);
  const bKeys = Object.keys(b);
  if (aKeys.length !== bKeys.length) return false;
  return aKeys.every((k) => a[k] === b[k]);
}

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
  permissionMode: "auto" | "edit" | "plan";
  theme: "light" | "dark" | "system";
  
  // 3-Panel Layout States
  activeContext: ContextFile[];
  pendingApprovals: ApprovalRequest[];
  leftPanelOpen: boolean;
  rightPanelOpen: boolean;
  activeLeftTab: "context" | "history";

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
  setPermissionMode: (mode: "auto" | "edit" | "plan") => void;
  setWorkspacePath: (path: string | null) => void;
  setTheme: (theme: "light" | "dark" | "system") => void;
  
  setActiveContext: (files: ContextFile[]) => void;
  addPendingApproval: (approval: ApprovalRequest) => void;
  removePendingApproval: (tool: string, args: Record<string, unknown>) => void;
  setLeftPanelOpen: (open: boolean) => void;
  setRightPanelOpen: (open: boolean) => void;
  setActiveLeftTab: (tab: "context" | "history") => void;
  /** 侧边栏刷新版本号，分支等操作时递增以触发列表刷新 */
  sidebarVersion: number;
  refreshSidebar: () => void;
  /** 批量重置会话相关字段（新建/切换对话时使用） */
  resetSession: () => void;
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
  
  activeContext: [],
  pendingApprovals: [],
  leftPanelOpen: true,
  rightPanelOpen: false,
  activeLeftTab: "history",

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

  setActiveContext: (activeContext) => set({ activeContext }),
  
  addPendingApproval: (approval) =>
    set((state) => {
      const others = state.pendingApprovals.filter(
        (a) => a.tool !== approval.tool || !shallowEqual(a.args, approval.args)
      );
      return { pendingApprovals: [...others, approval] };
    }),

  removePendingApproval: (tool, args) =>
    set((state) => ({
      pendingApprovals: state.pendingApprovals.filter(
        (a) => a.tool !== tool || !shallowEqual(a.args, args)
      ),
    })),

  setLeftPanelOpen: (leftPanelOpen) => set({ leftPanelOpen }),
  setRightPanelOpen: (rightPanelOpen) => set({ rightPanelOpen }),
  setActiveLeftTab: (activeLeftTab) => set({ activeLeftTab }),

  sidebarVersion: 0,
  refreshSidebar: () => set((state) => ({ sidebarVersion: state.sidebarVersion + 1 })),

  resetSession: () =>
    set({
      messages: [],
      streamBuffer: "",
      agentState: "idle",
      isGenerating: false,
      lastUsage: null,
      isCompacting: false,
      activeContext: [],
      pendingApprovals: [],
    }),
}));
