import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool, readPlanFile } from "../../lib/api";
import { DiffEditor } from "@monaco-editor/react";
import ReactMarkdown from "react-markdown";
import { useState, useEffect, useRef, useCallback } from "react";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

const DIFF_PANEL_WIDTH = 500;

export default function DiffCanvas() {
  const { rightPanelOpen, setRightPanelOpen, pendingApprovals, removePendingApproval, theme, permissionMode } = useChatStore();
  const [isDark, setIsDark] = useState(false);
  const [renderSideBySide, setRenderSideBySide] = useState(false);
  const [planContent, setPlanContent] = useState<string | null>(null);
  const planShownRef = useRef<string | null>(null);

  const diffApprovals = pendingApprovals.filter(a => a.diff);
  const hasDiff = diffApprovals.length > 0;

  // 加载计划文件
  const loadPlan = useCallback(async () => {
    try { const c = await readPlanFile(); setPlanContent(c); } catch { setPlanContent(null); }
  }, []);

  // 首次加载 + 模式切换刷新
  useEffect(() => { loadPlan(); }, [permissionMode, loadPlan]);

  // 监听工具执行完成 → 实时刷新计划（模型写文件后立刻展示）
  useEffect(() => {
    const unlisten: (() => void)[] = [];
    import("@tauri-apps/api/event").then(({ listen }) => {
      // 每次工具执行完都检查计划文件是否更新
      listen("agent:tool_result", () => {
        if (permissionMode === "plan") loadPlan();
      }).then(fn => unlisten.push(fn));
      listen("context:updated", () => {
        if (permissionMode === "plan") loadPlan();
      }).then(fn => unlisten.push(fn));
      // agent:done 时刷新 + 自动展开
      listen("agent:done", async () => {
        const content = await readPlanFile();
        setPlanContent(content);
        if (content && content !== planShownRef.current) {
          planShownRef.current = content;
          setRightPanelOpen(true);
        }
      }).then(fn => unlisten.push(fn));
    });
    return () => { unlisten.forEach(fn => fn()); };
  }, [loadPlan, setRightPanelOpen, permissionMode]);

  // 决定显示什么：diff 优先（需要用户操作），其次计划
  const showDiff = hasDiff;
  const showPlan = !showDiff && planContent !== null;
  const isVisible = rightPanelOpen && (hasDiff || (showPlan && permissionMode === "plan"));

  // 有 diff 自动打开，Plan 模式有内容也打开
  useEffect(() => {
    if (hasDiff) setRightPanelOpen(true);
  }, [hasDiff, setRightPanelOpen]);

  // ── 窗口缩放 ──
  const [actualRender, setActualRender] = useState(isVisible);
  const toggleId = useRef(0);
  useEffect(() => {
    const currentId = ++toggleId.current;
    let cancelled = false;
    async function handleResize() {
      const win = getCurrentWindow();
      const maximized = await win.isMaximized();
      if (cancelled || currentId !== toggleId.current) return;
      if (maximized) { setActualRender(isVisible); return; }
      if (isVisible) {
        const factor = await win.scaleFactor();
        const physical = await win.innerSize();
        const logical = physical.toLogical(factor);
        await win.setSize(new LogicalSize(logical.width + DIFF_PANEL_WIDTH, logical.height));
        if (cancelled || currentId !== toggleId.current) return;
        setActualRender(true);
      } else {
        setActualRender(false);
        await new Promise(r => setTimeout(r, 50));
        if (cancelled || currentId !== toggleId.current) return;
        const factor = await win.scaleFactor();
        const physical = await win.innerSize();
        const logical = physical.toLogical(factor);
        await win.setSize(new LogicalSize(Math.max(800, logical.width - DIFF_PANEL_WIDTH), logical.height));
      }
    }
    handleResize().catch(console.error);
    return () => { cancelled = true; };
  }, [isVisible]);

  // ── 主题 ──
  useEffect(() => {
    const update = () => setIsDark(theme === "dark" || (theme === "system" && window.matchMedia('(prefers-color-scheme: dark)').matches));
    update();
    if (theme === "system") {
      const mq = window.matchMedia('(prefers-color-scheme: dark)');
      const h = (e: MediaQueryListEvent) => setIsDark(e.matches);
      mq.addEventListener('change', h);
      return () => mq.removeEventListener('change', h);
    }
  }, [theme]);

  if (!actualRender) return null;

  const edit = diffApprovals[0];
  const filePath = (edit?.args?.path as string) || "未知文件";
  const language = filePath.endsWith(".tsx") || filePath.endsWith(".ts") ? "typescript"
    : filePath.endsWith(".js") || filePath.endsWith(".jsx") ? "javascript"
    : filePath.endsWith(".rs") ? "rust"
    : filePath.endsWith(".json") ? "json"
    : filePath.endsWith(".md") ? "markdown"
    : filePath.endsWith(".css") ? "css" : filePath.endsWith(".html") ? "html" : "plaintext";

  const handleAccept = async () => {
    if (!edit) return;
    try { removePendingApproval(edit.tool, edit.args); await approveTool(); } catch (e) { console.error(e); }
  };
  const handleReject = async () => {
    if (!edit) return;
    try { removePendingApproval(edit.tool, edit.args); await denyTool(); } catch (e) { console.error(e); }
  };

  return (
    <aside className="flex w-[500px] shrink-0 flex-col border-l border-[var(--color-border)] bg-[var(--color-bg)] shadow-2xl z-20 transition-all duration-300">
      <div className="flex items-center justify-between border-b border-[var(--color-border)] px-3 py-2.5">
        <span className="text-xs font-medium text-[var(--color-text)]">
          {showDiff ? `提议的修改 — ${filePath}` : "计划文件 — .open-agent-plan.md"}
        </span>
        <div className="flex items-center gap-2">
          {showPlan && <button onClick={loadPlan} className="text-xs text-[var(--color-accent)] hover:underline">刷新</button>}
          {showDiff && (
            <label className="flex items-center gap-1 cursor-pointer text-xs text-[var(--color-text-secondary)] hover:text-[var(--color-text)]">
              <input type="checkbox" checked={renderSideBySide} onChange={(e) => setRenderSideBySide(e.target.checked)} className="rounded border-[var(--color-border)] bg-transparent" /> 分屏
            </label>
          )}
          <button onClick={() => setRightPanelOpen(false)} className="rounded p-1 hover:bg-black/5 dark:hover:bg-white/5 text-xs">✕</button>
        </div>
      </div>

      {/* Plan */}
      {showPlan && (
        <div className="flex-1 overflow-y-auto p-4">
          <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none">
            <ReactMarkdown>{planContent}</ReactMarkdown>
          </div>
        </div>
      )}

      {/* Diff */}
      {showDiff && edit && (
        <>
          <div className="flex-1 overflow-hidden">
            <DiffEditor
              height="100%" language={language}
              original={edit.diff?.original || ""} modified={edit.diff?.new || ""}
              theme={isDark ? "vs-dark" : "light"}
              options={{ renderSideBySide, readOnly: true, minimap: { enabled: false }, scrollBeyondLastLine: false, wordWrap: "on", fontSize: 13, fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', 'Courier New', monospace", lineNumbersMinChars: 4, folding: true, scrollbar: { verticalScrollbarSize: 10, horizontalScrollbarSize: 10 } }}
              loading={<div className="flex h-full items-center justify-center text-sm text-[var(--color-text-secondary)]">加载 Diff 引擎中<span className="animate-pulse">...</span></div>}
            />
          </div>
          <div className="flex gap-2 border-t border-[var(--color-border)] p-4 bg-[var(--color-bg-secondary)]">
            <button onClick={handleReject} className="flex-1 rounded-lg border border-red-500/50 bg-red-500/10 py-2.5 text-sm font-medium text-red-600 transition-colors hover:bg-red-500/20">拒绝</button>
            <button onClick={handleAccept} className="flex-1 rounded-lg bg-[var(--color-accent)] py-2.5 text-sm font-medium text-white transition-opacity hover:opacity-90 shadow-sm">接受</button>
          </div>
        </>
      )}
    </aside>
  );
}
