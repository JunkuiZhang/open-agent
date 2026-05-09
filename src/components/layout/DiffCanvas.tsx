import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool, readPlanFile } from "../../lib/api";
import { DiffEditor } from "@monaco-editor/react";
import ReactMarkdown from "react-markdown";
import { useState, useEffect, useRef, useCallback } from "react";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

const DIFF_PANEL_WIDTH = 500;
type RightTab = "diff" | "plan";

export default function DiffCanvas() {
  const { rightPanelOpen, setRightPanelOpen, pendingApprovals, removePendingApproval, theme, permissionMode } = useChatStore();
  const [isDark, setIsDark] = useState(false);
  const [renderSideBySide, setRenderSideBySide] = useState(false);
  const [activeTab, setActiveTab] = useState<RightTab>("plan");
  const [planContent, setPlanContent] = useState<string | null>(null);

  const diffApprovals = pendingApprovals.filter(a => a.diff);

  const loadPlan = useCallback(async () => {
    try { const c = await readPlanFile(); setPlanContent(c); } catch { setPlanContent(null); }
  }, []);

  useEffect(() => { loadPlan(); }, [permissionMode, loadPlan]);

  // 监听 agent:done — 模型可能刚写完计划文件
  useEffect(() => {
    const unlisten: (() => void)[] = [];
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen("agent:done", () => { loadPlan(); }).then(fn => unlisten.push(fn));
    });
    return () => { unlisten.forEach(fn => fn()); };
  }, [loadPlan]);

  // 有 diff → 切换到 Diff Tab
  useEffect(() => {
    if (diffApprovals.length > 0) { setActiveTab("diff"); setRightPanelOpen(true); }
  }, [diffApprovals.length > 0]);

  // Plan 模式 → 默认打开右面板
  useEffect(() => {
    if (permissionMode === "plan") { setActiveTab("plan"); setRightPanelOpen(true); }
  }, [permissionMode]);

  const isVisible = rightPanelOpen && (activeTab === "diff" ? diffApprovals.length > 0 : true);

  // ── 窗口缩放逻辑 ──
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

  // ── Diff Tab 内容 ──
  const edit = diffApprovals[0];
  if (activeTab === "diff" && !edit) return null;

  const filePath = (edit?.args?.path as string) || "未知文件";
  const language = filePath.endsWith(".tsx") || filePath.endsWith(".ts") ? "typescript"
    : filePath.endsWith(".js") || filePath.endsWith(".jsx") ? "javascript"
    : filePath.endsWith(".rs") ? "rust"
    : filePath.endsWith(".json") ? "json"
    : filePath.endsWith(".md") ? "markdown"
    : filePath.endsWith(".css") ? "css"
    : filePath.endsWith(".html") ? "html"
    : "plaintext";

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
      {/* Tab 切换 */}
      <div className="flex items-center border-b border-[var(--color-border)]">
        <button
          onClick={() => setActiveTab("plan")}
          className={`flex-1 py-2.5 text-xs font-medium transition-colors ${activeTab === "plan" ? "text-[var(--color-accent)] border-b-2 border-[var(--color-accent)]" : "text-[var(--color-text-secondary)] hover:text-[var(--color-text)]"}`}
        >
          计划 (Plan)
        </button>
        <button
          onClick={() => { if (diffApprovals.length > 0) setActiveTab("diff"); }}
          className={`flex-1 py-2.5 text-xs font-medium transition-colors ${activeTab === "diff" ? "text-[var(--color-accent)] border-b-2 border-[var(--color-accent)]" : "text-[var(--color-text-secondary)] hover:text-[var(--color-text)]"} ${diffApprovals.length === 0 ? "opacity-50 cursor-not-allowed" : ""}`}
        >
          Diff {diffApprovals.length > 0 && `(${diffApprovals.length})`}
        </button>
        <button onClick={() => setRightPanelOpen(false)} className="px-3 py-2.5 text-xs hover:bg-black/5 dark:hover:bg-white/5">✕</button>
      </div>

      {/* Plan Tab */}
      {activeTab === "plan" && (
        <div className="flex-1 overflow-y-auto p-4">
          <div className="flex items-center justify-between mb-3">
            <span className="text-xs text-[var(--color-text-secondary)]">.open-agent-plan.md</span>
            <button onClick={loadPlan} className="text-xs text-[var(--color-accent)] hover:underline">刷新</button>
          </div>
          {planContent ? (
            <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none">
              <ReactMarkdown>{planContent}</ReactMarkdown>
            </div>
          ) : (
            <p className="text-xs text-[var(--color-text-secondary)]">
              {permissionMode === "plan" ? "等待模型写入计划..." : "无计划文件。切换到 Plan 模式开始制定计划。"}
            </p>
          )}
        </div>
      )}

      {/* Diff Tab */}
      {activeTab === "diff" && edit && (
        <>
          <div className="flex items-center justify-between border-b border-[var(--color-border)] p-3">
            <h3 className="text-sm font-bold flex items-center gap-2">
              提议的修改
              <span className="text-xs font-normal text-[var(--color-text-secondary)] px-2 py-0.5 rounded bg-[var(--color-bg-secondary)] border border-[var(--color-border)]">{filePath}</span>
            </h3>
            <label className="flex items-center gap-1 cursor-pointer text-xs text-[var(--color-text-secondary)] hover:text-[var(--color-text)]">
              <input type="checkbox" checked={renderSideBySide} onChange={(e) => setRenderSideBySide(e.target.checked)} className="rounded border-[var(--color-border)] bg-transparent" /> 分屏
            </label>
          </div>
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
