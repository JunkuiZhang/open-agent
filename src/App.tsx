/**
 * Open-Agent 根组件。
 * 包含主布局和全局状态提供者。
 */
import { useEffect } from "react";
import AppShell from "./components/layout/AppShell";
import EmptyState from "./components/layout/EmptyState";
import ChatView from "./components/chat/ChatView";
import { useChatStore } from "./stores/chatStore";
import { listConversations, getWorkspace, getConfig } from "./lib/api";

export default function App() {
  const { activeId, setConversations, setWorkspacePath, setActiveModelName, setActiveAgentName, theme } =
    useChatStore();

  // 监听并应用主题
  useEffect(() => {
    const root = window.document.documentElement;
    root.classList.remove("light", "dark");
    if (theme === "system") {
      const systemTheme = window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
      root.classList.add(systemTheme);
    } else {
      root.classList.add(theme);
    }
  }, [theme]);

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

  // 加载模型/Agent 名称
  useEffect(() => {
    getConfig().then((cfg) => {
      if (cfg.models.length > 0) setActiveModelName(cfg.models[0].name);
      if (cfg.agents.length > 0) setActiveAgentName(cfg.agents[0].name);
    }).catch(() => {});
  }, [setActiveModelName, setActiveAgentName]);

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
