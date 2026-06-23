/**
 * 对话状态管理（Zustand）。
 * 管理对话列表、活跃对话、消息、生成状态和流式缓冲区。
 * 思考内容作为 thinking 角色消息内联在消息数组中，无需额外全局状态。
 */

import { create } from "zustand";
import type {
  ActivityEntry,
  ContextFileEntry,
  ConversationSummary,
  Message,
  AgentState,
  ContextStats,
  ApprovalRequest,
  FileChangeRecord,
} from "../types/chat";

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
  pendingApprovals: ApprovalRequest[];
  activeFileChange: FileChangeRecord | null;
  approvalHistory: ActivityEntry[];
  activityTimeline: ActivityEntry[];
  contextFiles: ContextFileEntry[];
  lastTodoToolCall: { id: string; timestamp: number } | null;
  leftPanelOpen: boolean;
  rightPanelOpen: boolean;
  activeLeftTab: "tasks" | "history" | "activity";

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
  
  addPendingApproval: (approval: ApprovalRequest) => void;
  setActiveFileChange: (change: FileChangeRecord | null) => void;
  removePendingApproval: (tool: string, args: Record<string, unknown>) => void;
  recordApproval: (entry: ActivityEntry) => void;
  updateLatestApproval: (tool: string, target: string, status: "approved" | "denied") => void;
  addActivity: (entry: ActivityEntry) => void;
  updateActivity: (id: string, updates: Partial<ActivityEntry>) => void;
  setContextFiles: (files: ContextFileEntry[]) => void;
  setLastTodoToolCall: (value: { id: string; timestamp: number } | null) => void;
  setLeftPanelOpen: (open: boolean) => void;
  setRightPanelOpen: (open: boolean) => void;
  setActiveLeftTab: (tab: "tasks" | "history" | "activity") => void;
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
  
  pendingApprovals: [],
  activeFileChange: null,
  approvalHistory: [],
  activityTimeline: [],
  contextFiles: [],
  lastTodoToolCall: null,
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

  addPendingApproval: (approval) =>
    set((state) => {
      const others = state.pendingApprovals.filter(
        (a) => a.tool !== approval.tool || !shallowEqual(a.args, approval.args)
      );
      return { pendingApprovals: [...others, approval] };
    }),

  setActiveFileChange: (activeFileChange) => set({ activeFileChange }),

  removePendingApproval: (tool, args) =>
    set((state) => ({
      pendingApprovals: state.pendingApprovals.filter(
        (a) => a.tool !== tool || !shallowEqual(a.args, args)
      ),
    })),

  recordApproval: (entry) =>
    set((state) => ({
      approvalHistory: [entry, ...state.approvalHistory].slice(0, 50),
    })),

  updateLatestApproval: (tool, target, status) =>
    set((state) => {
      let updated = false;
      const apply = (entry: ActivityEntry) => {
        if (!updated && entry.type === "approval" && entry.tool === tool && entry.target === target) {
          updated = true;
          return { ...entry, status };
        }
        return entry;
      };
      const approvalHistory = state.approvalHistory.map(apply);
      updated = false;
      const activityTimeline = state.activityTimeline.map(apply);
      return { approvalHistory, activityTimeline };
    }),

  addActivity: (entry) =>
    set((state) => ({
      activityTimeline: [entry, ...state.activityTimeline].slice(0, 100),
    })),

  updateActivity: (id, updates) =>
    set((state) => ({
      activityTimeline: state.activityTimeline.map((entry) =>
        entry.id === id ? { ...entry, ...updates } : entry,
      ),
    })),

  setContextFiles: (contextFiles) => set({ contextFiles }),

  setLastTodoToolCall: (lastTodoToolCall) => set({ lastTodoToolCall }),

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
      pendingApprovals: [],
      activeFileChange: null,
      approvalHistory: [],
      activityTimeline: [],
      contextFiles: [],
      lastTodoToolCall: null,
    }),
}));
