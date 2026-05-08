/**
 * 自定义标题栏 — 替换系统原生窗口装饰。
 * 支持窗口拖拽、最小化、最大化/还原、关闭。
 */
import { useState, useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

export default function TitleBar() {
  const [isMaximized, setIsMaximized] = useState(false);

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
    "flex items-center justify-center w-11 h-8 text-[var(--color-text-secondary)] hover:text-[var(--color-text)] hover:bg-black/10 dark:hover:bg-white/10 transition-colors";
  const closeBtnClass =
    "flex items-center justify-center w-11 h-8 text-[var(--color-text-secondary)] hover:text-white hover:bg-red-500 transition-colors";

  return (
    <div
      data-tauri-drag-region
      className="flex items-center justify-between h-8 bg-[var(--color-bg-secondary)] border-b border-[var(--color-border)] select-none shrink-0"
    >
      {/* 左侧：应用名 */}
      <div className="flex items-center gap-2 pl-3">
        <span className="text-xs font-medium text-[var(--color-text-secondary)]">
          Open Agent
        </span>
      </div>

      {/* 右侧：窗口控制按钮 */}
      <div className="flex items-center">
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
