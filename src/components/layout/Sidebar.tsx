/**
 * 左侧边栏 — 对话列表、新建按钮、设置入口。
 * 双击可重命名，消息数在每次生成完成后自动刷新。
 */
import { useEffect, useState, useCallback, useRef } from "react";
import { useChatStore } from "../../stores/chatStore";
import { useShallow } from "zustand/react/shallow";
import {
  listConversations,
  newConversation,
  deleteConversation,
  renameConversation,
  getConversationHistory,
  getWorkspace,
} from "../../lib/api";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import type { ConversationSummary } from "../../types/chat";
import type { AgentDoneEvent } from "../../types/events";
import SettingsPanel from "../settings/SettingsPanel";
import TaskList from "./TaskList";
import ActivityPanel from "./ActivityPanel";

export default function Sidebar() {
  const {
    conversations, setConversations,
    activeId, setActiveId, setMessages, setWorkspacePath,
    leftPanelOpen, setLeftPanelOpen, activeLeftTab, setActiveLeftTab, sidebarVersion,
    resetSession,
  } = useChatStore(
    useShallow((s) => ({
      conversations: s.conversations,
      setConversations: s.setConversations,
      activeId: s.activeId,
      setActiveId: s.setActiveId,
      setMessages: s.setMessages,
      setWorkspacePath: s.setWorkspacePath,
      leftPanelOpen: s.leftPanelOpen,
      setLeftPanelOpen: s.setLeftPanelOpen,
      activeLeftTab: s.activeLeftTab,
      setActiveLeftTab: s.setActiveLeftTab,
      sidebarVersion: s.sidebarVersion,
      resetSession: s.resetSession,
    }))
  );
  const [showSettings, setShowSettings] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState("");
  const [sidebarWidth, setSidebarWidth] = useState(
    () => Number(localStorage.getItem("sidebarWidth")) || 256
  );
  const resizing = useRef(false);
  const MIN_SIDEBAR_WIDTH = 180;

  const startResize = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    resizing.current = true;
    const startX = e.clientX;
    const startWidth = sidebarWidth;

    const onMove = (ev: MouseEvent) => {
      if (!resizing.current) return;
      const delta = ev.clientX - startX;
      setSidebarWidth(Math.max(MIN_SIDEBAR_WIDTH, Math.min(startWidth + delta, 600)));
    };

    const onUp = () => {
      resizing.current = false;
      document.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseup", onUp);
      document.body.style.cursor = "";
      document.body.style.userSelect = "";
    };

    document.body.style.cursor = "col-resize";
    document.body.style.userSelect = "none";
    document.addEventListener("mousemove", onMove);
    document.addEventListener("mouseup", onUp);
  }, [sidebarWidth]);

  // 持久化宽度变化
  useEffect(() => {
    if (!resizing.current) {
      localStorage.setItem("sidebarWidth", String(sidebarWidth));
    }
  }, [sidebarWidth]);

  const loadList = () => {
    listConversations().then(setConversations).catch(console.error);
  };

  useEffect(() => {
    loadList();
  }, []);

  // 分支等操作触发刷新
  useEffect(() => {
    loadList();
  }, [sidebarVersion]);

  // 每次生成完成后刷新消息数
  useTauriEvent<AgentDoneEvent>("agent:done", () => {
    loadList();
  });

  const handleNew = async () => {
    try {
      const { conversationId } = await newConversation();
      resetSession();
      setActiveId(conversationId);
      setWorkspacePath(null);
      loadList();
    } catch (e) {
      console.error("创建对话失败：", e);
    }
  };

  const handleSelect = async (id: string) => {
    if (id === activeId) return;
    try {
      const history = await getConversationHistory(id);
      const ws = await getWorkspace(id);
      resetSession();
      setActiveId(id);
      setMessages(history);
      setWorkspacePath(ws);
    } catch (e) {
      console.error("加载对话历史失败：", e);
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await deleteConversation(id);
      if (activeId === id) {
        resetSession();
        setActiveId(null);
      }
      loadList();
    } catch (e) {
      console.error("删除对话失败：", e);
    }
  };

  const startRename = (id: string, current: string) => {
    setEditingId(id);
    setEditTitle(current);
  };

  const submitRename = async (id: string) => {
    if (editTitle.trim()) {
      try {
        await renameConversation(id, editTitle.trim());
      } catch (e) {
        console.error("重命名失败：", e);
      }
    }
    setEditingId(null);
    loadList();
  };

  const handleContextMenu = (e: React.MouseEvent, id: string, title: string) => {
    e.preventDefault();
    startRename(id, title);
  };

  const collapsed = !leftPanelOpen;

  return (
    <>
      <aside
        className={`flex flex-col border-r border-[var(--color-border)] bg-[var(--color-bg-secondary)] z-50 shrink-0 relative transition-[width] duration-200 ease-in-out overflow-hidden ${collapsed ? "items-center" : ""}`}
        style={{ width: collapsed ? 48 : sidebarWidth }}
      >
        {/* 拖拽区（窗口移动用，贴顶） */}
        {collapsed && <div data-tauri-drag-region className="w-full h-2 shrink-0" />}

        {/* 顶部 Logo + 折叠/展开 */}
        <div data-tauri-drag-region className="flex items-center shrink-0 select-none"
          style={{ height: 40, paddingLeft: collapsed ? 0 : 16, paddingRight: collapsed ? 0 : 16, justifyContent: collapsed ? "center" : "space-between" }}>
          {collapsed ? (
            <div className="flex flex-col items-center w-full gap-1">
              <svg className="w-5 h-5 text-[var(--color-text-secondary)] opacity-40 pointer-events-none" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                <path strokeLinecap="round" strokeLinejoin="round" d="M13 10V3L4 14h7v7l9-11h-7z" />
              </svg>
              <button onClick={() => setLeftPanelOpen(true)} className="p-1 text-[var(--color-text-secondary)] hover:text-[var(--color-text)] transition-colors" title="展开侧边栏">
                <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M13 5l7 7-7 7M5 5l7 7-7 7" /></svg>
              </button>
            </div>
          ) : (
            <>
              <div className="flex items-center gap-2 pointer-events-none">
                <svg className="w-4 h-4 text-[var(--color-text-secondary)]" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                  <path strokeLinecap="round" strokeLinejoin="round" d="M13 10V3L4 14h7v7l9-11h-7z" />
                </svg>
                <span className="text-xs font-semibold tracking-wider text-[var(--color-text-secondary)]">OPEN AGENT</span>
              </div>
              <button onClick={() => setLeftPanelOpen(false)} className="p-1.5 rounded-md text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 transition-colors" title="收起侧边栏">
                <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M11 19l-7-7 7-7m8 14l-7-7 7-7" /></svg>
              </button>
            </>
          )}
        </div>

        {collapsed ? (
          <>
            {/* 折叠态：对话快速切换 */}
            <div className="flex-1 overflow-y-auto w-full px-1.5 py-2 space-y-1">
              {conversations.slice(0, 10).map((conv) => (
                <button
                  key={conv.id}
                  onClick={() => handleSelect(conv.id)}
                  title={conv.title}
                  className={`w-full aspect-square rounded-lg flex items-center justify-center text-xs font-medium transition-colors ${
                    activeId === conv.id
                      ? "bg-black/10 dark:bg-white/10 text-[var(--color-text)]"
                      : "text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 hover:text-[var(--color-text)]"
                  }`}
                >
                  {conv.title.charAt(0)}
                </button>
              ))}
              {conversations.length > 10 && (
                <div className="text-[10px] text-[var(--color-text-secondary)] text-center pt-1">+{conversations.length - 10}</div>
              )}
            </div>
            <button onClick={handleNew} className="p-2 text-[var(--color-text-secondary)] hover:text-[var(--color-accent)] transition-colors" title="新建对话">
              <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 5v14m-7-7h14" /></svg>
            </button>
          </>
        ) : (
          <>
            {/* Tab 切换 */}
            <div className="flex items-center justify-between px-3 pt-2 pb-1">
              <div className="flex space-x-1 rounded-lg bg-black/5 dark:bg-white/5 p-1 w-full">
                <button onClick={() => setActiveLeftTab("tasks")} className={`flex-1 rounded-md px-2 py-1 text-xs font-medium transition-colors ${activeLeftTab === "tasks" ? "bg-[var(--color-bg)] text-[var(--color-text)] shadow-sm" : "text-[var(--color-text-secondary)] hover:text-[var(--color-text)]"}`}>Tasks</button>
                <button onClick={() => setActiveLeftTab("activity")} className={`flex-1 rounded-md px-2 py-1 text-xs font-medium transition-colors ${activeLeftTab === "activity" ? "bg-[var(--color-bg)] text-[var(--color-text)] shadow-sm" : "text-[var(--color-text-secondary)] hover:text-[var(--color-text)]"}`}>Activity</button>
                <button onClick={() => setActiveLeftTab("history")} className={`flex-1 rounded-md px-2 py-1 text-xs font-medium transition-colors ${activeLeftTab === "history" ? "bg-[var(--color-bg)] text-[var(--color-text)] shadow-sm" : "text-[var(--color-text-secondary)] hover:text-[var(--color-text)]"}`}>History</button>
              </div>
            </div>

            <div hidden={activeLeftTab !== "history"} className="flex-1 flex flex-col min-h-0">
                <div className="p-3">
                  <button onClick={handleNew} className="w-full flex items-center justify-center gap-2 rounded-lg bg-black/5 dark:bg-white/5 px-4 py-2 text-sm font-medium text-[var(--color-text)] hover:bg-black/10 dark:hover:bg-white/10 transition-colors">
                    <span className="text-[var(--color-text-secondary)]">+</span> 新建对话
                  </button>
                </div>
                <div className="flex-1 overflow-y-auto px-2">
                  {conversations.map((conv) => (
                    <div
                      key={conv.id}
                      onClick={() => handleSelect(conv.id)}
                      onDoubleClick={() => startRename(conv.id, conv.title)}
                      onContextMenu={(e) => handleContextMenu(e, conv.id, conv.title)}
                      className={`group mb-1 cursor-pointer rounded-lg px-3 py-2 text-sm transition-colors ${
                        activeId === conv.id ? "bg-black/5 dark:bg-white/10 text-[var(--color-text)] font-medium" : "text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 hover:text-[var(--color-text)]"
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        {editingId === conv.id ? (
                          <input autoFocus value={editTitle} onChange={(e) => setEditTitle(e.target.value)} onBlur={() => submitRename(conv.id)} onKeyDown={(e) => { if (e.key === "Enter") submitRename(conv.id); if (e.key === "Escape") setEditingId(null); }} onClick={(e) => e.stopPropagation()} className="w-full rounded bg-[var(--color-bg)] px-1 py-0.5 text-xs text-[var(--color-text)] outline-none ring-1 ring-[var(--color-accent)]" />
                        ) : (
                          <span className="truncate">{conv.title}</span>
                        )}
                        <button onClick={(e) => { e.stopPropagation(); handleDelete(conv.id); }} className="ml-1 rounded px-1 text-xs opacity-40 hover:opacity-100 group-hover:opacity-60 transition-opacity">✕</button>
                      </div>
                      <div className="mt-0.5 text-xs opacity-50 font-normal">{conv.messageCount} 条消息</div>
                    </div>
                  ))}
                </div>
            </div>
            <div hidden={activeLeftTab !== "tasks"} className="flex-1 flex flex-col min-h-0">
              <TaskList />
            </div>
            <div hidden={activeLeftTab !== "activity"} className="flex-1 flex flex-col min-h-0">
              <ActivityPanel />
            </div>
          </>
        )}

        {/* 底部：设置（展开态）+ 拖拽手柄 */}
        {!collapsed && (
          <div className="border-t border-[var(--color-border)] p-3">
            <button onClick={() => setShowSettings(true)} className="w-full rounded-lg px-4 py-2 text-sm font-medium text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 hover:text-[var(--color-text)] transition-colors">
              设置
            </button>
          </div>
        )}

        {/* 折叠态底部设置 */}
        {collapsed && (
          <button onClick={() => setShowSettings(true)} className="p-2 text-[var(--color-text-secondary)] hover:text-[var(--color-text)] transition-colors" title="设置">
            <svg className="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.066 2.573c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.573 1.066c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.066-2.573c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z" /><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" /></svg>
          </button>
        )}

        {/* 拖拽手柄（仅展开态） */}
        {!collapsed && (
          <div onMouseDown={startResize} className="absolute right-0 top-0 bottom-0 w-1.5 cursor-col-resize hover:bg-[var(--color-accent)]/30 transition-colors z-10" title="拖拽调整侧边栏宽度" />
        )}
      </aside>

      {showSettings && <SettingsPanel onClose={() => setShowSettings(false)} />}
    </>
  );
}
