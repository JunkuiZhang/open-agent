/**
 * 底部状态栏 — Agent 状态指示、工作空间、上下文窗口统计。
 * 右下角模型名可点击展开 Token 用量详情。
 */
import { useState } from "react";
import { useChatStore } from "../../stores/chatStore";

const STATE_LABELS: Record<string, string> = {
  idle: "就绪",
  thinking: "思考中...",
  executing_tool: "执行工具中...",
  responding: "生成回复中...",
  done: "完成",
  error: "错误",
};

const WINDOW_SIZE = 64000;

export default function StatusBar() {
  const { agentState, isGenerating, workspacePath, lastUsage, messages } =
    useChatStore();
  const [showStats, setShowStats] = useState(false);

  // 估算上下文窗口用量（当前消息数 + 最后一次响应）
  const estimatedTokens = lastUsage?.totalTokens ?? 0;
  const usagePct = estimatedTokens > 0 ? (estimatedTokens / WINDOW_SIZE) * 100 : 0;

  return (
    <div className="relative flex h-7 items-center justify-between border-t border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-4 text-xs text-[var(--color-text-secondary)]">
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
        <div className="flex items-center gap-1">
          <div className="h-1.5 w-12 overflow-hidden rounded-full bg-[var(--color-bg)]">
            <div
              className="h-full rounded-full transition-all duration-500"
              style={{
                width: `${Math.min(usagePct, 100)}%`,
                backgroundColor: usagePct > 80 ? "#f87171" : usagePct > 50 ? "#fbbf24" : "#6366f1",
              }}
            />
          </div>
          {lastUsage && (
            <span className="font-mono">
              {lastUsage.totalTokens >= 1000
                ? `${(lastUsage.totalTokens / 1000).toFixed(1)}k`
                : lastUsage.totalTokens}
            </span>
          )}
        </div>

        {/* 模型名 — 可点击展开统计 */}
        <button
          onClick={() => setShowStats(!showStats)}
          className="cursor-pointer hover:text-[var(--color-accent)] transition-colors"
        >
          deepseek-chat
        </button>
      </div>

      {/* 统计弹出面板 */}
      {showStats && (
        <div className="absolute bottom-7 right-2 z-50 w-64 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] p-4 shadow-xl text-xs">
          <h3 className="mb-3 font-medium text-[var(--color-text)]">上下文窗口</h3>

          {/* 用量条 */}
          <div className="mb-1 flex justify-between font-mono">
            <span>
              {estimatedTokens >= 1000
                ? `${(estimatedTokens / 1000).toFixed(1)}k`
                : estimatedTokens}
            </span>
            <span>{WINDOW_SIZE >= 1000 ? `${(WINDOW_SIZE / 1000).toFixed(0)}k` : WINDOW_SIZE}</span>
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

          {lastUsage && (
            <>
              <div className="mb-2 border-t border-[var(--color-border)]" />
              <div className="space-y-1">
                <div className="flex justify-between">
                  <span>输入 tokens</span>
                  <span className="font-mono">{lastUsage.promptTokens.toLocaleString()}</span>
                </div>
                <div className="flex justify-between">
                  <span>输出 tokens</span>
                  <span className="font-mono">{lastUsage.completionTokens.toLocaleString()}</span>
                </div>
                <div className="flex justify-between font-medium">
                  <span>总计</span>
                  <span className="font-mono">{lastUsage.totalTokens.toLocaleString()}</span>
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
              <span>deepseek-chat</span>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
