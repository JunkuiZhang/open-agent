/**
 * 自定义标题栏 — 全局状态中心。
 * 支持窗口拖拽、最小化、最大化/还原、关闭。
 */
import { useState, useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useChatStore } from "../../stores/chatStore";

export default function TitleBar() {
  const [isMaximized, setIsMaximized] = useState(false);
  const { agentState, conversations, activeId } = useChatStore();

  useEffect(() => {
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized);

    const unlisten = win.onResized(() => {
      win.isMaximized().then(setIsMaximized);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const handleMinimize = () => getCurrentWindow().minimize();
  const handleToggleMaximize = async () => {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    setIsMaximized(await win.isMaximized());
  };
  const handleClose = () => getCurrentWindow().close();

  const btnClass =
    "flex items-center justify-center w-11 h-10 text-[var(--color-text-secondary)] hover:text-[var(--color-text)] hover:bg-black/10 dark:hover:bg-white/10 transition-colors";
  const closeBtnClass =
    "flex items-center justify-center w-11 h-10 text-[var(--color-text-secondary)] hover:text-white hover:bg-red-500 transition-colors";

  // Status and Title logic
  const activeConv = conversations.find(c => c.id === activeId);
  const title = activeConv ? activeConv.title : "新对话";

  let statusDot = "bg-[var(--color-text-secondary)]";
  let statusAnim = "";
  let statusText = "";

  if (agentState === "thinking") {
    statusDot = "bg-[var(--color-accent)]";
    statusAnim = "animate-ping";
    statusText = "思考中";
  } else if (agentState === "executing") {
    statusDot = "bg-orange-500";
    statusAnim = "animate-pulse";
    statusText = "执行中";
  } else if (agentState === "responding") {
    statusDot = "bg-green-500";
    statusAnim = "animate-pulse";
    statusText = "回复中";
  } else if (agentState === "error") {
    statusDot = "bg-red-500";
    statusText = "发生错误";
  } else {
    statusDot = "bg-transparent border border-[var(--color-border)]";
  }

  return (
    <div
      data-tauri-drag-region
      className="relative flex items-center justify-between h-10 bg-[var(--color-bg)] border-b border-[var(--color-border)] select-none shrink-0 z-50"
    >
      {/* 左侧：应用名与图标 */}
      <div className="flex-1 flex items-center gap-2 pl-4 pointer-events-none" data-tauri-drag-region>
        <svg className="w-4 h-4 text-[var(--color-text-secondary)]" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
          <path strokeLinecap="round" strokeLinejoin="round" d="M13 10V3L4 14h7v7l9-11h-7z" />
        </svg>
        <span className="text-xs font-semibold tracking-wider text-[var(--color-text-secondary)]">
          OPEN AGENT
        </span>
      </div>

      {/* 居中：灵动状态岛 */}
      <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 flex items-center pointer-events-none" data-tauri-drag-region>
        <div className="flex items-center gap-3 px-4 py-1.5 rounded-full bg-black/5 dark:bg-white/5 border border-[var(--color-border)] shadow-sm max-w-[400px]">
          {statusText && (
             <div className="flex items-center gap-1.5 shrink-0">
                <span className="relative flex h-2 w-2">
                  {statusAnim && <span className={`absolute inline-flex h-full w-full rounded-full opacity-75 ${statusDot} ${statusAnim}`}></span>}
                  <span className={`relative inline-flex rounded-full h-2 w-2 ${statusDot}`}></span>
                </span>
                <span className="text-[10px] font-medium text-[var(--color-text-secondary)]">{statusText}</span>
                <div className="w-px h-3 bg-[var(--color-border)] mx-1"></div>
             </div>
          )}
          <span className="truncate text-xs font-medium text-[var(--color-text)]">
             {title}
          </span>
        </div>
      </div>

      {/* 右侧：窗口控制按钮 */}
      <div className="flex-1 flex justify-end items-center h-full" data-tauri-drag-region>
        {/* 无额外快捷按钮，保持纯粹 */}
        <button onClick={handleMinimize} className={btnClass} title="最小化">
          <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" strokeWidth={1.5}>
            <path strokeLinecap="round" strokeLinejoin="round" d="M5 12h14" />
          </svg>
        </button>
        <button onClick={handleToggleMaximize} className={btnClass} title={isMaximized ? "还原" : "最大化"}>
          {isMaximized ? (
            <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" strokeWidth={1.5}>
              <path strokeLinecap="round" strokeLinejoin="round" d="M8 9h7v7H8z" />
              <path strokeLinecap="round" strokeLinejoin="round" d="M16 9h2v9H9v-2" />
            </svg>
          ) : (
            <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" strokeWidth={1.5}>
              <path strokeLinecap="round" strokeLinejoin="round" d="M4 8h16v12H4z" />
            </svg>
          )}
        </button>
        <button onClick={handleClose} className={closeBtnClass} title="关闭">
          <svg className="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" strokeWidth={1.5}>
            <path strokeLinecap="round" strokeLinejoin="round" d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </div>
    </div>
  );
}
