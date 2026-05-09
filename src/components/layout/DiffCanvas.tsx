import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool } from "../../lib/api";
import { DiffEditor } from "@monaco-editor/react";
import { useState, useEffect, useRef } from "react";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

const DIFF_PANEL_WIDTH = 500;

export default function DiffCanvas() {
  const { rightPanelOpen, setRightPanelOpen, pendingApprovals, removePendingApproval, theme } = useChatStore();
  const [isDark, setIsDark] = useState(false);
  const [renderSideBySide, setRenderSideBySide] = useState(false); // Default to unified for smaller screens

  const diffApprovals = pendingApprovals.filter(a => a.diff);

  // UI 层管理面板开关：有 diff 时自动打开，无 diff 时自动关闭
  useEffect(() => {
    if (diffApprovals.length > 0) {
      setRightPanelOpen(true);
    } else if (rightPanelOpen) {
      setRightPanelOpen(false);
    }
  }, [diffApprovals.length > 0]);

  const isVisible = rightPanelOpen && diffApprovals.length > 0;

  const [actualRender, setActualRender] = useState(isVisible);
  const toggleId = useRef(0);

  // 窗口自动扩展逻辑 — 用递增 ID 取消过期异步操作
  useEffect(() => {
    const currentId = ++toggleId.current;
    let cancelled = false;

    async function handleResize() {
      const win = getCurrentWindow();
      const maximized = await win.isMaximized();
      if (cancelled || currentId !== toggleId.current) return;

      if (maximized) {
        setActualRender(isVisible);
        return;
      }

      if (isVisible) {
        // 展开面板：先向外扩展原生窗口，再渲染 DOM 面板
        const factor = await win.scaleFactor();
        const physical = await win.innerSize();
        const logical = physical.toLogical(factor);
        await win.setSize(new LogicalSize(logical.width + DIFF_PANEL_WIDTH, logical.height));
        if (cancelled || currentId !== toggleId.current) return;
        setActualRender(true);
      } else {
        // 关闭面板：先从 DOM 移除面板，再向内收缩原生窗口
        setActualRender(false);
        // 等一帧让 React 卸载 DOM
        await new Promise(r => setTimeout(r, 50));
        if (cancelled || currentId !== toggleId.current) return;

        const factor = await win.scaleFactor();
        const physical = await win.innerSize();
        const logical = physical.toLogical(factor);
        const newWidth = Math.max(800, logical.width - DIFF_PANEL_WIDTH);
        await win.setSize(new LogicalSize(newWidth, logical.height));
      }
    }

    handleResize().catch(console.error);
    return () => { cancelled = true; };
  }, [isVisible]);

  useEffect(() => {
    const updateTheme = () => {
      const dark = theme === "dark" || (theme === "system" && window.matchMedia('(prefers-color-scheme: dark)').matches);
      setIsDark(dark);
    };
    updateTheme();
    
    if (theme === "system") {
      const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
      const listener = (e: MediaQueryListEvent) => setIsDark(e.matches);
      mediaQuery.addEventListener('change', listener);
      return () => mediaQuery.removeEventListener('change', listener);
    }
  }, [theme]);

  if (!actualRender) {
    return null;
  }

  // 目前仅展示第一个 pending 的 diff
  const edit = diffApprovals[0];

  // 防止在关闭面板的渲染周期中，因为没有待审批项而解构 undefined 导致白屏崩溃
  if (!edit) {
    return null;
  }

  const handleAccept = async () => {
    try {
      removePendingApproval(edit.tool, edit.args);
      await approveTool();
    } catch (e) {
      console.error("Failed to apply edit:", e);
      alert("Failed to apply edit: " + String(e));
    }
  };

  const handleReject = async () => {
    try {
      removePendingApproval(edit.tool, edit.args);
      await denyTool();
    } catch (e) {
      console.error("Failed to reject edit:", e);
    }
  };
  
  // 简单推断语言（可以根据文件后缀扩展，默认 typescript）
  const filePath = edit.args.path as string || "未知文件";
  const language = filePath.endsWith(".tsx") || filePath.endsWith(".ts") ? "typescript" 
                 : filePath.endsWith(".js") || filePath.endsWith(".jsx") ? "javascript"
                 : filePath.endsWith(".rs") ? "rust"
                 : filePath.endsWith(".json") ? "json"
                 : filePath.endsWith(".md") ? "markdown"
                 : filePath.endsWith(".css") ? "css"
                 : filePath.endsWith(".html") ? "html"
                 : "plaintext";

  return (
    <aside className="flex w-[500px] shrink-0 flex-col border-l border-[var(--color-border)] bg-[var(--color-bg)] shadow-2xl z-20 transition-all duration-300">
      <div className="flex items-center justify-between border-b border-[var(--color-border)] p-3">
        <h3 className="text-sm font-bold flex items-center gap-2">
          提议的修改
          <span className="text-xs font-normal text-[var(--color-text-secondary)] px-2 py-0.5 rounded bg-[var(--color-bg-secondary)] border border-[var(--color-border)]">
            {filePath}
          </span>
        </h3>
        <div className="flex items-center gap-3">
          <label className="flex items-center gap-1 cursor-pointer text-xs text-[var(--color-text-secondary)] hover:text-[var(--color-text)] transition-colors">
            <input 
              type="checkbox" 
              checked={renderSideBySide} 
              onChange={(e) => setRenderSideBySide(e.target.checked)}
              className="rounded border-[var(--color-border)] bg-transparent"
            />
            分屏模式 (Split)
          </label>
          <button
            onClick={() => setRightPanelOpen(false)}
            className="rounded p-1 hover:bg-black/5 dark:hover:bg-white/5 transition-colors"
          >
            ✕
          </button>
        </div>
      </div>
      
      <div className="flex-1 overflow-hidden">
        <DiffEditor
          height="100%"
          language={language}
          original={edit.diff?.original || ""}
          modified={edit.diff?.new || ""}
          theme={isDark ? "vs-dark" : "light"}
          options={{
            renderSideBySide,
            readOnly: true,
            minimap: { enabled: false },
            scrollBeyondLastLine: false,
            wordWrap: "on",
            fontSize: 13,
            fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', 'Courier New', monospace",
            lineNumbersMinChars: 4,
            folding: true,
            scrollbar: {
              verticalScrollbarSize: 10,
              horizontalScrollbarSize: 10,
            }
          }}
          loading={
            <div className="flex h-full items-center justify-center text-sm text-[var(--color-text-secondary)]">
              加载 Diff 引擎中<span className="animate-pulse">...</span>
            </div>
          }
        />
      </div>

      <div className="flex gap-2 border-t border-[var(--color-border)] p-4 bg-[var(--color-bg-secondary)]">
        <button
          onClick={handleReject}
          className="flex-1 rounded-lg border border-red-500/50 bg-red-500/10 py-2.5 text-sm font-medium text-red-600 transition-colors hover:bg-red-500/20"
        >
          拒绝 (Reject)
        </button>
        <button
          onClick={handleAccept}
          className="flex-1 rounded-lg bg-[var(--color-accent)] py-2.5 text-sm font-medium text-white transition-opacity hover:opacity-90 shadow-sm"
        >
          接受 (Accept)
        </button>
      </div>
    </aside>
  );
}
