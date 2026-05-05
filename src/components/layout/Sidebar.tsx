/**
 * 左侧边栏 — 对话列表、新建按钮、设置入口。
 */
import { useEffect, useState } from "react";
import { useChatStore } from "../../stores/chatStore";
import {
  listConversations,
  newConversation,
  deleteConversation,
} from "../../lib/api";
import type { ConversationSummary } from "../../types/chat";
import SettingsPanel from "../settings/SettingsPanel";

export default function Sidebar() {
  const { activeId, setActiveId, setMessages, setStreamBuffer, setAgentState, setIsGenerating, setWorkspacePath } =
    useChatStore();
  const [conversations, setConversations] = useState<ConversationSummary[]>([]);
  const [showSettings, setShowSettings] = useState(false);

  const loadList = () => {
    listConversations().then(setConversations).catch(console.error);
  };

  useEffect(() => {
    loadList();
  }, []);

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

  const handleSelect = (id: string) => {
    setActiveId(id);
    setStreamBuffer("");
    setAgentState("idle");
    setIsGenerating(false);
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

  return (
    <>
      <aside className="flex w-64 flex-col border-r border-[var(--color-border)] bg-[var(--color-bg-secondary)]">
        {/* 新建按钮 */}
        <div className="p-3">
          <button
            onClick={handleNew}
            className="w-full rounded-lg border border-[var(--color-accent)] px-4 py-2 text-sm font-medium text-[var(--color-accent)] hover:bg-[var(--color-accent)] hover:text-white transition-colors"
          >
            + 新建对话
          </button>
        </div>

        {/* 对话列表 */}
        <div className="flex-1 overflow-y-auto px-2">
          {conversations.map((conv) => (
            <div
              key={conv.id}
              onClick={() => handleSelect(conv.id)}
              className={`group mb-1 cursor-pointer rounded-lg px-3 py-2 text-sm transition-colors ${
                activeId === conv.id
                  ? "bg-[var(--color-accent)] text-white"
                  : "hover:bg-[var(--color-border)]"
              }`}
            >
              <div className="flex items-center justify-between">
                <span className="truncate">{conv.title}</span>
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
              <div className="mt-0.5 text-xs opacity-50">
                {conv.messageCount} 条消息
              </div>
            </div>
          ))}
        </div>

        {/* 底部操作 */}
        <div className="border-t border-[var(--color-border)] p-3">
          <button
            onClick={() => setShowSettings(true)}
            className="w-full rounded-lg px-4 py-2 text-sm text-[var(--color-text-secondary)] hover:bg-[var(--color-border)] transition-colors"
          >
            设置
          </button>
        </div>
      </aside>

      {showSettings && <SettingsPanel onClose={() => setShowSettings(false)} />}
    </>
  );
}
