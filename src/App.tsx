/**
 * Open-Agent 根组件。
 * 包含主布局和全局状态提供者。
 */
import { useEffect } from "react";
import AppShell from "./components/layout/AppShell";
import EmptyState from "./components/layout/EmptyState";
import ChatView from "./components/chat/ChatView";
import { useChatStore } from "./stores/chatStore";
import { listConversations, getWorkspace } from "./lib/api";

export default function App() {
  const { activeId, setConversations, setWorkspacePath } = useChatStore();

  // 加载对话列表
  useEffect(() => {
    listConversations().then(setConversations).catch(console.error);
  }, [setConversations]);

  // 加载工作空间
  useEffect(() => {
    getWorkspace().then((path) => {
      if (path) setWorkspacePath(path);
    }).catch(() => {});
  }, [setWorkspacePath]);

  // 监听工作空间变更
  useEffect(() => {
    const setup = async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const unlisten = await listen<{ path: string }>("workspace:changed", (e) => {
        setWorkspacePath(e.payload.path);
      });
      return unlisten;
    };
    let cleanup: (() => void) | undefined;
    setup().then((fn) => { cleanup = fn; });
    return () => { cleanup?.(); };
  }, [setWorkspacePath]);

  return (
    <AppShell>
      {activeId ? <ChatView /> : <EmptyState />}
    </AppShell>
  );
}
