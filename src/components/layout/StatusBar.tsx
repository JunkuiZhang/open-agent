/**
 * 底部状态栏 — Agent 状态指示、工作空间、上下文窗口统计。
 * 右下角模型名可点击展开 Token 用量详情。
 */
import { useState } from "react";
import { useChatStore } from "../../stores/chatStore";
import { useShallow } from "zustand/react/shallow";
import ContextStatsPopup from "./ContextStatsPopup";

const STATE_LABELS: Record<string, string> = {
  idle: "就绪",
  thinking: "思考中...",
  executing: "执行工具中...",
  executing_tool: "执行工具中...",
  responding: "生成回复中...",
  done: "完成",
  error: "错误",
};

export default function StatusBar() {
  const { agentState, isGenerating, workspacePath, lastUsage, messages, activeModelName, permissionMode, setPermissionMode, contextFiles } =
    useChatStore(
      useShallow((s) => ({
        agentState: s.agentState,
        isGenerating: s.isGenerating,
        workspacePath: s.workspacePath,
        lastUsage: s.lastUsage,
        messages: s.messages,
        activeModelName: s.activeModelName,
        permissionMode: s.permissionMode,
        setPermissionMode: s.setPermissionMode,
        contextFiles: s.contextFiles,
      }))
    );
  const [showStats, setShowStats] = useState(false);

  // 使用后端 TokenCounter 计算的真实上下文用量和窗口大小
  const contextTokens = lastUsage?.contextTokens ?? 0;
  const contextWindow = lastUsage?.contextWindow ?? 64000;
  const roundUsage = lastUsage?.usage;
  const usagePct = contextTokens > 0 ? (contextTokens / contextWindow) * 100 : 0;

  return (
    <div className="relative flex h-8 items-center justify-between border-t border-[var(--color-border)] bg-[var(--color-bg)] px-4 text-[11px] text-[var(--color-text-secondary)]">
      <div className="flex items-center gap-2">
        <span
          className={`inline-block h-1.5 w-1.5 rounded-full ${
            isGenerating
              ? "animate-pulse bg-yellow-400"
              : agentState === "error"
                ? "bg-red-400"
                : "bg-green-400"
          }`}
        />
        <span>{STATE_LABELS[agentState] || agentState}</span>
      </div>

      <div className="flex items-center gap-3">
        {workspacePath && (
          <span title={workspacePath} className="max-w-[200px] truncate">
            {workspacePath.split("/").pop() || workspacePath}
          </span>
        )}
        {/* 上下文用量指示条 */}
        <div className="flex items-center gap-1.5">
          <div className="h-1 w-16 overflow-hidden rounded-full bg-black/5 dark:bg-white/10">
            <div
              className="h-full rounded-full transition-all duration-500"
              style={{
                width: `${Math.min(usagePct, 100)}%`,
                backgroundColor: usagePct > 80 ? "#f87171" : usagePct > 50 ? "#fbbf24" : "var(--color-accent)",
              }}
            />
          </div>
          {lastUsage && (
            <span className="font-mono text-[10px]">
              {contextTokens >= 1000
                ? `${(contextTokens / 1000).toFixed(1)}k`
                : contextTokens}
            </span>
          )}
        </div>

        {/* 权限模式三态切换：Auto → Edit → Plan → Auto */}
        <button
          onClick={() => {
            const next: Record<"auto" | "edit" | "plan", "auto" | "edit" | "plan"> = {
              plan: "edit",
              edit: "auto",
              auto: "plan",
            };
            setPermissionMode(next[permissionMode]);
          }}
          className={`rounded border px-1.5 py-0.5 text-[10px] font-medium transition-colors ${
            permissionMode === "auto"
              ? "border-green-500/30 bg-green-500/10 text-green-600 dark:text-green-400"
              : permissionMode === "plan"
                ? "border-blue-500/30 bg-blue-500/10 text-blue-600 dark:text-blue-400"
                : "border-yellow-500/30 bg-yellow-500/10 text-yellow-600 dark:text-yellow-400"
          }`}
          title={
            permissionMode === "auto"
              ? "自动批准所有工具"
              : permissionMode === "plan"
                ? "Plan 模式：只读探索 + 制定计划"
                : "写入/命令需确认"
          }
        >
          {permissionMode === "auto" ? "Auto" : permissionMode === "plan" ? "Plan" : "Edit"}
        </button>

        {/* 模型名 — 可点击展开统计 */}
        <button
          onClick={() => setShowStats(!showStats)}
          className="cursor-pointer hover:text-[var(--color-accent)] transition-colors"
        >
{activeModelName}
        </button>
      </div>

      {showStats && (
        <ContextStatsPopup
          contextTokens={contextTokens}
          contextWindow={contextWindow}
          usagePct={usagePct}
          lastUsage={lastUsage}
          roundUsage={roundUsage}
          messageCount={messages.length}
          activeModelName={activeModelName}
          contextFiles={contextFiles}
        />
      )}
    </div>
  );
}
