import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool, readPlanFile, reviewPlan } from "../../lib/api";
import { DiffEditor } from "@monaco-editor/react";
import ReactMarkdown from "react-markdown";
import { useState, useEffect, useRef, useCallback } from "react";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

const DIFF_PANEL_WIDTH = 500;

export default function DiffCanvas() {
  const {
    rightPanelOpen,
    setRightPanelOpen,
    pendingApprovals,
    removePendingApproval,
    activeFileChange,
    setActiveFileChange,
    theme,
    permissionMode,
    setPermissionMode,
  } = useChatStore();
  const [isDark, setIsDark] = useState(false);
  const [renderSideBySide, setRenderSideBySide] = useState(false);
  const [planContent, setPlanContent] = useState<string | null>(null);
  const [inReview, setInReview] = useState(false);
  const [reviewComment, setReviewComment] = useState("");
  const [showAcceptDropdown, setShowAcceptDropdown] = useState(false);
  const planShownRef = useRef<string | null>(null);

  const diffApprovals = pendingApprovals.filter(a => a.diff);
  const hasDiff = diffApprovals.length > 0;
  const showHistoryDiff = !hasDiff && activeFileChange !== null;

  const loadPlan = useCallback(async () => {
    try { const c = await readPlanFile(); setPlanContent(c); } catch { setPlanContent(null); }
  }, []);

  // 初始加载 + 模式切换刷新
  useEffect(() => { loadPlan(); }, [permissionMode, loadPlan]);

  // plan:updated — 模型写完计划，实时加载并自动展开面板
  useTauriEvent("plan:updated", async () => {
    const content = await readPlanFile();
    setPlanContent(content);
    if (content) setRightPanelOpen(true);
  });

  // plan:review — 模型写完计划，等待用户审查
  useTauriEvent<{ content: string }>("plan:review", (event) => {
    setPlanContent(event.content);
    setInReview(true);
    setActualRender(true);
    setRightPanelOpen(true);
  });

  const handleReview = async (action: "approve" | "modify" | "reject") => {
    await reviewPlan({ action, ...(action === "modify" ? { comment: reviewComment } : {}) });
    setInReview(false);
    setReviewComment("");
    if (!hasDiff) setActualRender(false);
    // 批准后自动切换到 Edit 模式，模型会直接开始执行计划
    if (action === "approve") setPermissionMode("edit");
  };

  // agent:done — 刷新 + 有内容时自动展开
  useTauriEvent("agent:done", async () => {
    const content = await readPlanFile();
    setPlanContent(content);
    if (content && content !== planShownRef.current) {
      planShownRef.current = content;
      setRightPanelOpen(true);
    }
  });

  const showDiff = hasDiff;
  const showPlan = !showDiff && !showHistoryDiff && planContent !== null;
  const isVisible = rightPanelOpen && (showDiff || showHistoryDiff || (showPlan && permissionMode === "plan"));

  // 有 diff 自动打开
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
  const filePath = showHistoryDiff
    ? activeFileChange.path
    : (edit?.args?.path as string) || "未知文件";
  const language = filePath.endsWith(".tsx") || filePath.endsWith(".ts") ? "typescript"
    : filePath.endsWith(".js") || filePath.endsWith(".jsx") ? "javascript"
    : filePath.endsWith(".rs") ? "rust"
    : filePath.endsWith(".json") ? "json"
    : filePath.endsWith(".md") ? "markdown"
    : filePath.endsWith(".css") ? "css" : filePath.endsWith(".html") ? "html" : "plaintext";

  return (
    <aside className="flex w-[500px] shrink-0 flex-col border-l border-[var(--color-border)] bg-[var(--color-bg)] shadow-2xl z-20 transition-all duration-300">
      <div className="flex items-center justify-between border-b border-[var(--color-border)] px-3 py-2.5">
        <span className="text-xs font-medium text-[var(--color-text)]">
          {showDiff ? `提议的修改 — ${filePath}` : showHistoryDiff ? `本轮修改 — ${filePath}` : ".open-agent-plan.md"}
        </span>
        <div className="flex items-center gap-2">
          {showPlan && <button onClick={loadPlan} className="text-xs text-[var(--color-accent)] hover:underline">刷新</button>}
          {(showDiff || showHistoryDiff) && (
            <label className="flex items-center gap-1 cursor-pointer text-xs text-[var(--color-text-secondary)]">
              <input type="checkbox" checked={renderSideBySide} onChange={(e) => setRenderSideBySide(e.target.checked)} /> 分屏
            </label>
          )}
          <button
            onClick={() => {
              setRightPanelOpen(false);
              if (showHistoryDiff) setActiveFileChange(null);
            }}
            className="rounded p-1 hover:bg-black/5 dark:hover:bg-white/5 text-xs"
          >
            ✕
          </button>
        </div>
      </div>

      {showPlan && (
        <>
          <div className="flex-1 overflow-y-auto p-4">
            <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none">
              <ReactMarkdown>{planContent}</ReactMarkdown>
            </div>
          </div>
          {inReview && (
            <div className="border-t border-[var(--color-border)] p-4 bg-[var(--color-bg-secondary)] space-y-3">
              <textarea
                value={reviewComment}
                onChange={(e) => setReviewComment(e.target.value)}
                placeholder="修改意见（可选）..."
                className="w-full rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] px-3 py-2 text-xs outline-none resize-none"
                rows={2}
              />
              <div className="flex gap-2">
                <button
                  onClick={() => handleReview("reject")}
                  className="flex-1 rounded-lg border border-red-500/50 bg-red-500/10 py-2 text-xs font-medium text-red-600 hover:bg-red-500/20"
                >
                  拒绝，重写
                </button>
                <button
                  onClick={() => handleReview("modify")}
                  className="flex-1 rounded-lg border border-yellow-500/50 bg-yellow-500/10 py-2 text-xs font-medium text-yellow-600 hover:bg-yellow-500/20"
                >
                  修改意见
                </button>
                <button
                  onClick={() => handleReview("approve")}
                  className="flex-1 rounded-lg bg-[var(--color-accent)] py-2 text-xs font-medium text-white hover:opacity-90"
                >
                  批准，开始执行
                </button>
              </div>
            </div>
          )}
        </>
      )}

      {showDiff && edit && (
        <>
          <div className="flex-1 overflow-hidden">
            <DiffEditor height="100%" language={language}
              original={edit.diff?.original || ""} modified={edit.diff?.new || ""}
              theme={isDark ? "vs-dark" : "light"}
              options={{ renderSideBySide, readOnly: true, minimap: { enabled: false }, scrollBeyondLastLine: false, wordWrap: "on", fontSize: 13 }}
              loading={<div className="flex h-full items-center justify-center text-sm text-[var(--color-text-secondary)]">加载 Diff 引擎中<span className="animate-pulse">...</span></div>}
            />
          </div>
          <div className="flex gap-2 border-t border-[var(--color-border)] p-4 bg-[var(--color-bg-secondary)]">
            <button onClick={async () => { if (!edit) return; try { removePendingApproval(edit.tool, edit.args); await denyTool(); } catch (e) { console.error(e); } }} className="flex-1 rounded-lg border border-red-500/50 bg-red-500/10 py-2.5 text-sm font-medium text-red-600 hover:bg-red-500/20">拒绝</button>
            <div className="flex-1 relative">
              <div className="flex">
                <button onClick={async () => { if (!edit) return; setShowAcceptDropdown(false); try { removePendingApproval(edit.tool, edit.args); await approveTool(); } catch (e) { console.error(e); } }} className="flex-1 rounded-l-lg bg-[var(--color-accent)] py-2.5 text-sm font-medium text-white hover:opacity-90 shadow-sm">
                  接受
                </button>
                <button onClick={() => setShowAcceptDropdown(!showAcceptDropdown)} className="rounded-r-lg bg-[var(--color-accent)] px-2 py-2.5 text-sm font-medium text-white hover:opacity-90 shadow-sm border-l border-white/20">
                  <svg className={`w-3 h-3 transition-transform ${showAcceptDropdown ? "rotate-180" : ""}`} fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M19 9l-7 7-7-7" /></svg>
                </button>
              </div>
              {showAcceptDropdown && (
                <div className="absolute bottom-full right-0 mb-1 w-52 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] shadow-lg z-50">
                  <button
                    onClick={async () => { if (!edit) return; setShowAcceptDropdown(false); try { removePendingApproval(edit.tool, edit.args); setPermissionMode("auto"); await approveTool(); } catch (e) { console.error(e); } }}
                    className="w-full rounded-lg px-3 py-2.5 text-left text-sm hover:bg-green-50 dark:hover:bg-green-900/20 transition-colors"
                  >
                    <div className="font-medium text-[var(--color-text)]">切换到 Auto 并接受</div>
                    <div className="text-[11px] text-[var(--color-text-secondary)] mt-0.5">后续修改自动批准，不再弹出</div>
                  </button>
                </div>
              )}
            </div>
          </div>
        </>
      )}

      {showHistoryDiff && activeFileChange && (
        <>
          {(activeFileChange.original_truncated || activeFileChange.modified_truncated) && (
            <div className="border-b border-yellow-500/30 bg-yellow-500/10 px-3 py-2 text-xs text-yellow-700 dark:text-yellow-300">
              这个历史 Diff 内容较大，已截断保存；增删行统计仍基于完整内容。
            </div>
          )}
          <div className="flex-1 overflow-hidden">
            <DiffEditor height="100%" language={language}
              original={activeFileChange.original} modified={activeFileChange.modified}
              theme={isDark ? "vs-dark" : "light"}
              options={{ renderSideBySide, readOnly: true, minimap: { enabled: false }, scrollBeyondLastLine: false, wordWrap: "on", fontSize: 13 }}
              loading={<div className="flex h-full items-center justify-center text-sm text-[var(--color-text-secondary)]">加载 Diff 引擎中<span className="animate-pulse">...</span></div>}
            />
          </div>
        </>
      )}
    </aside>
  );
}
