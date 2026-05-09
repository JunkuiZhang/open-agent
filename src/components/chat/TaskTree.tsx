/**
 * TaskTree — Codex 风格的工具执行展示组件。
 * 设计特色：
 * - 过渡文本作为普通段落自然融入对话流
 * - 思考耗时显示为小标签
 * - 工具操作显示为干净的卡片行
 * - 历史状态可折叠，带操作计数摘要
 */
import { useState, useEffect, useMemo } from "react";
import type { Message, AgentState } from "../../types/chat";
import { toolLabel } from "../../lib/toolLabels";

/** 工具类别图标与配色 */
const TOOL_STYLE: Record<string, { icon: string; color: string }> = {
  read_file:  { icon: "📄", color: "text-blue-500" },
  write_file: { icon: "✏️", color: "text-emerald-500" },
  edit_file:  { icon: "✏️", color: "text-emerald-500" },
  list_dir:   { icon: "📁", color: "text-amber-500" },
  bash:       { icon: "⚡", color: "text-orange-500" },
  grep:       { icon: "🔍", color: "text-violet-500" },
  glob:       { icon: "🔍", color: "text-violet-500" },
  get_project_context: { icon: "📋", color: "text-cyan-500" },
};

const defaultStyle = { icon: "⚙️", color: "text-gray-500" };

/** 从路径中提取文件名 */
function basename(path: string): string {
  if (!path) return "";
  const parts = path.split("/");
  return parts[parts.length - 1] || path;
}

/** 生成操作摘要，例如 "读取 3 个文件 · 写入 2 个文件" */
function summarizeTools(tools: Message[]): string {
  const counts: Record<string, number> = {};
  for (const t of tools) {
    const label = t.toolName ? toolLabel(t.toolName) : "操作";
    counts[label] = (counts[label] || 0) + 1;
  }
  return Object.entries(counts)
    .map(([label, count]) => `${label} ×${count}`)
    .join("  ·  ");
}

export default function TaskTree({
  tools,
  isHistorical,
  agentState,
  thinkingDurationMs,
}: {
  tools: Message[];
  isHistorical: boolean;
  agentState: AgentState;
  thinkingDurationMs?: number;
}) {
  const [expanded, setExpanded] = useState(!isHistorical);
  /** 各工具的错误详情是否展开（默认折叠） */
  const [expandedErrors, setExpandedErrors] = useState<Record<string, boolean>>({});

  useEffect(() => {
    setExpanded(!isHistorical);
  }, [isHistorical]);

  const summary = useMemo(() => summarizeTools(tools), [tools]);

  // 没有工具且为历史状态时不显示
  if (isHistorical && tools.length === 0) return null;

  // 基于本组工具自身的状态判断是否活跃（而非全局 agentState）
  const hasRunningTools = tools.some(t => t.toolStatus === "running");
  const isActive = !isHistorical && hasRunningTools;

  return (
    <div className="mx-2 my-3">
      {/* 思考耗时标签 */}
      {(thinkingDurationMs || (!isHistorical && agentState === "thinking")) && (
        <div className="flex items-center gap-1.5 mb-2 px-1">
          <span className="text-xs text-[var(--color-text-secondary)]">
            {agentState === "thinking" && !thinkingDurationMs
              ? "思考中..."
              : `思考 ${((thinkingDurationMs || 0) / 1000).toFixed(0)}s`
            }
          </span>
        </div>
      )}

      {/* 工具操作区域 */}
      {tools.length > 0 && (
        <div className="rounded-lg border border-[var(--color-border)] overflow-hidden">
          {/* 摘要行 — 可折叠 */}
          <button
            onClick={() => setExpanded(!expanded)}
            className="w-full flex items-center justify-between px-3 py-2 text-xs text-[var(--color-text-secondary)] hover:bg-[var(--color-bg-secondary)] transition-colors"
          >
            <div className="flex items-center gap-2">
              {isActive && (
                <span className="relative flex h-1.5 w-1.5">
                  <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-[var(--color-accent)] opacity-75" />
                  <span className="relative inline-flex rounded-full h-1.5 w-1.5 bg-[var(--color-accent)]" />
                </span>
              )}
              <span>
                {isActive
                  ? `正在执行 ${tools.length} 项操作...`
                  : summary || `${tools.length} 项操作`
                }
              </span>
            </div>
            <svg
              className={`w-3.5 h-3.5 transition-transform duration-200 ${expanded ? "rotate-180" : ""}`}
              fill="none" stroke="currentColor" viewBox="0 0 24 24"
            >
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M19 9l-7 7-7-7" />
            </svg>
          </button>

          {/* 展开的工具列表 */}
          {expanded && (
            <div className="border-t border-[var(--color-border)]">
              {tools.map((tool, idx) => {
                const style = TOOL_STYLE[tool.toolName || ""] || defaultStyle;
                const target = tool.toolTarget || "";
                const displayName = basename(target) || (tool.toolName ? toolLabel(tool.toolName) : "");
                const isRunning = !isHistorical && tool.toolStatus === "running";
                const isError = tool.toolStatus === "error";

                return (
                  <div key={tool.id}>
                    <div
                      className={`flex items-center gap-3 px-3 py-2 text-sm transition-colors ${
                        idx > 0 ? "border-t border-[var(--color-border)]" : ""
                      } ${isRunning ? "bg-[var(--color-accent)]/5" : "hover:bg-[var(--color-bg-secondary)]"}`}
                    >
                      {/* 工具类别标签 */}
                      <span className={`text-xs font-medium w-16 shrink-0 ${style.color}`}>
                        {tool.toolName ? toolLabel(tool.toolName).replace("执行 Shell 命令", "执行") : "操作"}
                      </span>

                      {/* 文件名/命令 */}
                      <span className="flex-1 font-mono text-xs text-[var(--color-text)] truncate" title={target}>
                        {displayName}
                      </span>

                      {/* 耗时 */}
                      {tool.toolDurationMs !== undefined && !isRunning && (
                        <span className="text-[10px] text-[var(--color-text-secondary)] tabular-nums shrink-0">
                          {tool.toolDurationMs}ms
                        </span>
                      )}

                      {/* 状态指示器 */}
                      <span className="w-5 h-5 flex items-center justify-center shrink-0">
                        {isRunning ? (
                          <span className="inline-block w-3.5 h-3.5 border-2 border-[var(--color-accent)] border-t-transparent rounded-full animate-spin" />
                        ) : isError ? (
                          <svg className="w-4 h-4 text-red-500" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M6 18L18 6M6 6l12 12" />
                          </svg>
                        ) : (
                          <svg className="w-4 h-4 text-emerald-500" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                            <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M5 13l4 4L19 7" />
                          </svg>
                        )}
                      </span>
                    </div>

                    {/* 错误详情（默认折叠，点击工具行展开） */}
                    {isError && tool.toolErrorContent && (
                      <>
                        {expandedErrors[tool.id] ? (
                          <div className="border-t border-red-200 dark:border-red-900/50 bg-red-50 dark:bg-red-950/20 px-3 py-2">
                            <div className="flex items-center justify-between mb-1">
                              <span className="text-[10px] text-red-500 font-medium">错误详情</span>
                              <button
                                onClick={() => setExpandedErrors(prev => { const n = {...prev}; delete n[tool.id]; return n; })}
                                className="text-[10px] text-red-400 hover:text-red-600"
                              >
                                收起
                              </button>
                            </div>
                            <pre className="text-[11px] text-red-600 dark:text-red-400 whitespace-pre-wrap break-all font-mono leading-relaxed max-h-40 overflow-y-auto">
                              {tool.toolErrorContent}
                            </pre>
                          </div>
                        ) : (
                          <div
                            onClick={() => setExpandedErrors(prev => ({...prev, [tool.id]: true}))}
                            className="border-t border-red-200/50 dark:border-red-900/30 bg-red-50/50 dark:bg-red-950/10 px-3 py-1 text-[10px] text-red-400 hover:text-red-500 cursor-pointer"
                          >
                            点击查看错误详情
                          </div>
                        )}
                      </>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
