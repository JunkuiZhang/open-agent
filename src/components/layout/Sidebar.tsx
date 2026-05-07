/**
 * 左侧边栏 — 对话列表、新建按钮、设置入口。
 * 双击可重命名，消息数在每次生成完成后自动刷新。
 */
import { useEffect, useState } from "react";
import { useChatStore } from "../../stores/chatStore";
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

export default function Sidebar() {
  const { activeId, setActiveId, setMessages, setStreamBuffer, setAgentState, setIsGenerating, setWorkspacePath } =
    useChatStore();
  const [conversations, setConversations] = useState<ConversationSummary[]>([]);
  const [showSettings, setShowSettings] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState("");

  const loadList = () => {
    listConversations().then(setConversations).catch(console.error);
  };

  useEffect(() => {
    loadList();
  }, []);

  // 每次生成完成后刷新消息数
  useTauriEvent<AgentDoneEvent>("agent:done", () => {
    loadList();
  });

  const handleNew = async () => {
    try {
      const { conversationId } = await newConversation();
      setActiveId(conversationId);
      setMessages([]);
      setStreamBuffer("");
      setAgentState("idle");
      setIsGenerating(false);
      setWorkspacePath(null);
      loadList();
    } catch (e) {
      console.error("创建对话失败：", e);
    }
  };

  const handleSelect = async (id: string) => {
    setActiveId(id);
    setStreamBuffer("");
    setAgentState("idle");
    setIsGenerating(false);
    try {
      const history = await getConversationHistory(id);
      setMessages(history);
      // 加载对话绑定的工作空间
      const ws = await getWorkspace(id);
      setWorkspacePath(ws);
    } catch (e) {
      console.error("加载对话历史失败：", e);
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await deleteConversation(id);
      if (activeId === id) {
        setActiveId(null);
        setMessages([]);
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

  return (
    <>
      <aside className="flex w-64 flex-col border-r border-[var(--color-border)] bg-[var(--color-bg-secondary)]">
        <div className="p-3">
          <button
            onClick={handleNew}
            className="w-full flex items-center justify-center gap-2 rounded-lg bg-black/5 dark:bg-white/5 px-4 py-2 text-sm font-medium text-[var(--color-text)] hover:bg-black/10 dark:hover:bg-white/10 transition-colors"
          >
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
                activeId === conv.id
                  ? "bg-black/5 dark:bg-white/10 text-[var(--color-text)] font-medium"
                  : "text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 hover:text-[var(--color-text)]"
              }`}
            >
              <div className="flex items-center justify-between">
                {editingId === conv.id ? (
                  <input
                    autoFocus
                    value={editTitle}
                    onChange={(e) => setEditTitle(e.target.value)}
                    onBlur={() => submitRename(conv.id)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") submitRename(conv.id);
                      if (e.key === "Escape") setEditingId(null);
                    }}
                    onClick={(e) => e.stopPropagation()}
                    className="w-full rounded bg-[var(--color-bg)] px-1 py-0.5 text-xs text-[var(--color-text)] outline-none ring-1 ring-[var(--color-accent)]"
                  />
                ) : (
                  <span className="truncate">{conv.title}</span>
                )}
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    handleDelete(conv.id);
                  }}
                  className="ml-1 hidden rounded px-1 text-xs opacity-60 hover:opacity-100 group-hover:inline-block"
                >
                  ✕
                </button>
              </div>
              <div className="mt-0.5 text-xs opacity-50 font-normal">
                {conv.messageCount} 条消息
              </div>
            </div>
          ))}
        </div>

        <div className="border-t border-[var(--color-border)] p-3">
          <button
            onClick={() => setShowSettings(true)}
            className="w-full rounded-lg px-4 py-2 text-sm font-medium text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 hover:text-[var(--color-text)] transition-colors"
          >
            设置
          </button>
        </div>
      </aside>

      {showSettings && <SettingsPanel onClose={() => setShowSettings(false)} />}
    </>
  );
}
