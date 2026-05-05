/**
 * Open-Agent 根组件。
 * 包含主布局和全局状态提供者。
 */
import { useEffect } from "react";
import AppShell from "./components/layout/AppShell";
import EmptyState from "./components/layout/EmptyState";
import ChatView from "./components/chat/ChatView";
import { useChatStore } from "./stores/chatStore";
import { listConversations } from "./lib/api";

export default function App() {
  const { activeId, setConversations } = useChatStore();

  useEffect(() => {
    listConversations().then(setConversations).catch(console.error);
  }, [setConversations]);

  return (
    <AppShell>
      {activeId ? <ChatView /> : <EmptyState />}
    </AppShell>
  );
}
