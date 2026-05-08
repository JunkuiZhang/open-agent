/**
 * 对话状态管理（Zustand）。
 * 管理对话列表、活跃对话、消息、生成状态和流式缓冲区。
 * 思考内容作为 thinking 角色消息内联在消息数组中，无需额外全局状态。
 */

import { create } from "zustand";
import type { ConversationSummary, Message, AgentState, ContextStats, ContextFile, ApprovalRequest } from "../types/chat";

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
  setPermissionMode: (mode: "auto" | "edit") => void;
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
      // 避免重复的 pending approval
      const others = state.pendingApprovals.filter(
        (a) => a.tool !== approval.tool || JSON.stringify(a.args) !== JSON.stringify(approval.args)
      );
      // 如果带有 diff（文件修改），自动打开右侧面板
      return { 
        pendingApprovals: [...others, approval],
        ...(approval.diff ? { rightPanelOpen: true } : {})
      };
    }),
    
  removePendingApproval: (tool, args) =>
    set((state) => {
      const remaining = state.pendingApprovals.filter(
        (a) => a.tool !== tool || JSON.stringify(a.args) !== JSON.stringify(args)
      );
      // 如果没有剩下的文件修改，可以选择关闭右侧面板，但也可以保留让用户看 diff 记录。
      // 这里为了简便，如果没有任何 pending approval 且面板之前是被自动打开的，可以考虑不强制关闭，或者只有当关闭最后一个 diff 时关闭。
      const hasDiff = remaining.some(a => a.diff);
      return { 
        pendingApprovals: remaining,
        ...(!hasDiff && state.pendingApprovals.some(a => a.diff) ? { rightPanelOpen: false } : {})
      };
    }),

  setLeftPanelOpen: (leftPanelOpen) => set({ leftPanelOpen }),
  setRightPanelOpen: (rightPanelOpen) => set({ rightPanelOpen }),
  setActiveLeftTab: (activeLeftTab) => set({ activeLeftTab }),

  sidebarVersion: 0,
  refreshSidebar: () => set((state) => ({ sidebarVersion: state.sidebarVersion + 1 })),
}));
