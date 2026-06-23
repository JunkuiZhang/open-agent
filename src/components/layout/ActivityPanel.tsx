import { useChatStore } from "../../stores/chatStore";
import type { ActivityEntry } from "../../types/chat";
import { toolLabel } from "../../lib/toolLabels";

export default function ActivityPanel() {
  const activityTimeline = useChatStore((s) => s.activityTimeline);
  const approvalHistory = useChatStore((s) => s.approvalHistory);

  if (activityTimeline.length === 0 && approvalHistory.length === 0) {
    return (
      <div className="flex flex-1 items-center justify-center p-4">
        <div className="text-center text-xs text-[var(--color-text-secondary)]">
          暂无活动
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 overflow-y-auto px-3 py-3 text-xs">
      <Section title="工具时间线" entries={activityTimeline} />
      <Section title="审批历史" entries={approvalHistory} />
    </div>
  );
}

function Section({ title, entries }: { title: string; entries: ActivityEntry[] }) {
  if (entries.length === 0) return null;

  return (
    <div className="mb-4">
      <div className="mb-2 font-semibold text-[var(--color-text)]">{title}</div>
      <div className="space-y-1.5">
        {entries.map((entry) => (
          <ActivityRow key={`${entry.type}-${entry.id}-${entry.timestamp}`} entry={entry} />
        ))}
      </div>
    </div>
  );
}

function ActivityRow({ entry }: { entry: ActivityEntry }) {
  return (
    <div className="rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-2">
      <div className="flex items-center justify-between gap-2">
        <span className="font-medium text-[var(--color-text)]">{toolLabel(entry.tool)}</span>
        <StatusPill entry={entry} />
      </div>
      {entry.target && (
        <div className="mt-1 truncate font-mono text-[11px] text-[var(--color-text-secondary)]" title={entry.target}>
          {entry.target}
        </div>
      )}
      <div className="mt-1 flex items-center justify-between text-[10px] text-[var(--color-text-secondary)]">
        <span>{new Date(entry.timestamp).toLocaleTimeString()}</span>
        {entry.durationMs !== undefined && <span>{entry.durationMs}ms</span>}
      </div>
    </div>
  );
}

function StatusPill({ entry }: { entry: ActivityEntry }) {
  const label = statusLabel(entry);
  const className =
    entry.status === "error" || entry.status === "denied"
      ? "border-red-500/30 bg-red-500/10 text-red-600 dark:text-red-400"
      : entry.status === "success" || entry.status === "approved"
        ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400"
        : entry.riskLevel === "high"
          ? "border-red-500/30 bg-red-500/10 text-red-600 dark:text-red-400"
          : "border-amber-500/30 bg-amber-500/10 text-amber-600 dark:text-amber-400";

  return (
    <span className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] ${className}`}>
      {label}
    </span>
  );
}

function statusLabel(entry: ActivityEntry): string {
  if (entry.status === "running") return "执行中";
  if (entry.status === "success") return "完成";
  if (entry.status === "error") return "失败";
  if (entry.status === "approved") return "已批准";
  if (entry.status === "denied") return "已拒绝";
  if (entry.riskLevel === "high") return "待审批 高风险";
  if (entry.riskLevel === "medium") return "待审批 中风险";
  return "待审批";
}
