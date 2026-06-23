import type { ContextFileEntry, ContextStats } from "../../types/chat";

interface Props {
  contextTokens: number;
  contextWindow: number;
  usagePct: number;
  lastUsage: ContextStats | null;
  roundUsage: ContextStats["usage"] | undefined;
  messageCount: number;
  activeModelName: string;
  contextFiles: ContextFileEntry[];
}

export default function ContextStatsPopup({
  contextTokens,
  contextWindow,
  usagePct,
  lastUsage,
  roundUsage,
  messageCount,
  activeModelName,
  contextFiles,
}: Props) {
  return (
    <div className="absolute bottom-7 right-2 z-50 w-72 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] p-4 shadow-xl text-xs">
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

          {lastUsage.metrics && (
            <>
              <div className="mb-2 border-t border-[var(--color-border)]" />
              <div className="space-y-1">
                <div className="flex justify-between">
                  <span>工具成功</span>
                  <span className="font-mono">{lastUsage.metrics.toolSuccessCount}</span>
                </div>
                <div className="flex justify-between">
                  <span>工具失败</span>
                  <span className="font-mono">{lastUsage.metrics.toolErrorCount}</span>
                </div>
                <div className="flex justify-between">
                  <span>压缩次数</span>
                  <span className="font-mono">{lastUsage.metrics.compactionCount}</span>
                </div>
                {lastUsage.metrics.errorType && (
                  <div className="flex justify-between">
                    <span>错误类型</span>
                    <span>{lastUsage.metrics.errorType}</span>
                  </div>
                )}
              </div>
            </>
          )}

          <div className="mb-2 border-t border-[var(--color-border)]" />
          <div className="space-y-1">
            <div className="flex justify-between">
              <span>消息数</span>
              <span className="font-mono">{messageCount}</span>
            </div>
            <div className="flex justify-between">
              <span>模型</span>
              <span>{activeModelName}</span>
            </div>
          </div>

          {contextFiles.length > 0 && (
            <>
              <div className="mb-2 mt-2 border-t border-[var(--color-border)]" />
              <div className="mb-2 flex items-center justify-between">
                <span className="font-medium text-[var(--color-text)]">上下文文件</span>
                <span className="text-[var(--color-text-secondary)]">{contextFiles.length}</span>
              </div>
              <div className="max-h-32 space-y-1 overflow-y-auto pr-1">
                {contextFiles.slice(0, 12).map((file) => (
                  <div key={file.path} className="flex items-center justify-between gap-2">
                    <span className="truncate font-mono text-[10px]" title={file.path}>
                      {file.path}
                    </span>
                    <span className={`shrink-0 rounded px-1 py-0.5 text-[9px] ${statusClass(file.status)}`}>
                      {file.token_estimate.toLocaleString()}
                    </span>
                  </div>
                ))}
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}

function statusClass(status: ContextFileEntry["status"]): string {
  if (status === "modified") return "bg-amber-500/10 text-amber-600 dark:text-amber-400";
  if (status === "created") return "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400";
  return "bg-[var(--color-bg-secondary)] text-[var(--color-text-secondary)]";
}
