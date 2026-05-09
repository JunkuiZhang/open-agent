/**
 * 底部状态栏 — Agent 状态指示、工作空间、上下文窗口统计。
 * 右下角模型名可点击展开 Token 用量详情。
 */
import { useState } from "react";
import { useChatStore } from "../../stores/chatStore";
import { useShallow } from "zustand/react/shallow";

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
  const { agentState, isGenerating, workspacePath, lastUsage, messages, activeModelName, permissionMode, setPermissionMode } =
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

        {/* 权限模式切换 */}
        <button
          onClick={() => setPermissionMode(permissionMode === "auto" ? "edit" : "auto")}
          className={`rounded border px-1.5 py-0.5 text-[10px] font-medium transition-colors ${
            permissionMode === "auto"
              ? "border-green-500/30 bg-green-500/10 text-green-600 dark:text-green-400"
              : "border-yellow-500/30 bg-yellow-500/10 text-yellow-600 dark:text-yellow-400"
          }`}
          title={permissionMode === "auto" ? "自动批准所有工具" : "写入/命令需确认"}
        >
          {permissionMode === "auto" ? "Auto" : "Edit"}
        </button>

        {/* 模型名 — 可点击展开统计 */}
        <button
          onClick={() => setShowStats(!showStats)}
          className="cursor-pointer hover:text-[var(--color-accent)] transition-colors"
        >
{activeModelName}
        </button>
      </div>

      {/* 统计弹出面板 */}
      {showStats && (
        <div className="absolute bottom-7 right-2 z-50 w-64 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] p-4 shadow-xl text-xs">
          <h3 className="mb-3 font-medium text-[var(--color-text)]">上下文窗口</h3>

          {!lastUsage ? (
            <p className="text-[var(--color-text-secondary)]">发送消息后显示统计</p>
          ) : (
          <>
          {/* 用量条 */}
          <div className="mb-1 flex justify-between font-mono">
            <span>
              {contextTokens >= 1000
                ? `${(contextTokens / 1000).toFixed(1)}k`
                : contextTokens}
            </span>
            <span>
              {contextWindow >= 1000
                ? `${(contextWindow / 1000).toFixed(0)}k`
                : contextWindow}
            </span>
          </div>
          <div className="mb-3 h-2 w-full overflow-hidden rounded-full bg-[var(--color-bg-secondary)]">
            <div
              className="h-full rounded-full transition-all"
              style={{
                width: `${Math.min(usagePct, 100)}%`,
                backgroundColor: usagePct > 80 ? "#f87171" : usagePct > 50 ? "#fbbf24" : "#6366f1",
              }}
            />
          </div>
          <div className="mb-1 text-right text-[var(--color-text-secondary)]">
            {usagePct.toFixed(1)}%
          </div>

          {/* Token 分解 */}
          {lastUsage?.breakdown && (
            <>
              <div className="mb-2 border-t border-[var(--color-border)]" />
              <div className="space-y-1">
                <div className="flex justify-between">
                  <span>System Prompt</span>
                  <span className="font-mono">{lastUsage.breakdown.systemPrompt.toLocaleString()}</span>
                </div>
                <div className="flex justify-between">
                  <span>Tools</span>
                  <span className="font-mono">{lastUsage.breakdown.tools.toLocaleString()}</span>
                </div>
                <div className="flex justify-between">
                  <span>Messages</span>
                  <span className="font-mono">{lastUsage.breakdown.messages.toLocaleString()}</span>
                </div>
              </div>
              {/* 分解进度条 */}
              <div className="mt-2 flex h-1.5 overflow-hidden rounded-full bg-[var(--color-bg-secondary)]">
                {lastUsage.breakdown.systemPrompt > 0 && (
                  <div
                    className="bg-blue-400"
                    style={{ width: `${(lastUsage.breakdown.systemPrompt / contextTokens) * 100}%` }}
                  />
                )}
                {lastUsage.breakdown.tools > 0 && (
                  <div
                    className="bg-yellow-400"
                    style={{ width: `${(lastUsage.breakdown.tools / contextTokens) * 100}%` }}
                  />
                )}
                {lastUsage.breakdown.messages > 0 && (
                  <div
                    className="bg-green-400"
                    style={{ width: `${(lastUsage.breakdown.messages / contextTokens) * 100}%` }}
                  />
                )}
              </div>
              <div className="mt-1 flex gap-2 text-[10px] text-[var(--color-text-secondary)]">
                <span className="flex items-center gap-1">
                  <span className="inline-block h-2 w-2 rounded-full bg-blue-400" /> System
                </span>
                <span className="flex items-center gap-1">
                  <span className="inline-block h-2 w-2 rounded-full bg-yellow-400" /> Tools
                </span>
                <span className="flex items-center gap-1">
                  <span className="inline-block h-2 w-2 rounded-full bg-green-400" /> Messages
                </span>
              </div>
            </>
          )}

          {roundUsage && (
            <>
              <div className="mb-2 border-t border-[var(--color-border)]" />
              <div className="space-y-1">
                <div className="flex justify-between">
                  <span>本轮输入</span>
                  <span className="font-mono">{roundUsage.prompt_tokens.toLocaleString()}</span>
                </div>
                <div className="flex justify-between">
                  <span>本轮输出</span>
                  <span className="font-mono">{roundUsage.completion_tokens.toLocaleString()}</span>
                </div>
                <div className="flex justify-between font-medium">
                  <span>本轮总计</span>
                  <span className="font-mono">{roundUsage.total_tokens.toLocaleString()}</span>
                </div>
              </div>
            </>
          )}

          <div className="mb-2 border-t border-[var(--color-border)]" />
          <div className="space-y-1">
            <div className="flex justify-between">
              <span>消息数</span>
              <span className="font-mono">{messages.length}</span>
            </div>
            <div className="flex justify-between">
              <span>模型</span>
              <span>{activeModelName}</span>
            </div>
          </div>
          </>
          )}
        </div>
      )}
    </div>
  );
}
