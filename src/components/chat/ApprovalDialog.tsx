/**
 * 工具审批对话框 — edit 模式下对非只读工具弹出确认。
 */
import { useState } from "react";
import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool } from "../../lib/api";
import { toolLabel } from "../../lib/toolLabels";

export default function ApprovalDialog() {
  const { pendingApprovals, removePendingApproval } = useChatStore();
  const [processing, setProcessing] = useState(false);

  // 找出第一个没有 diff 的审批请求（针对普通工具，如 bash）
  const pending = pendingApprovals.find((a) => !a.diff);

  const handleApprove = async () => {
    if (!pending || processing) return;
    setProcessing(true);
    try {
      await approveTool();
    } finally {
      removePendingApproval(pending.tool, pending.args);
      setProcessing(false);
    }
  };

  const handleDeny = async () => {
    if (!pending || processing) return;
    setProcessing(true);
    try {
      await denyTool();
    } finally {
      removePendingApproval(pending.tool, pending.args);
      setProcessing(false);
    }
  };

  if (!pending) return null;

  const label = toolLabel(pending.tool);
  const detail = formatDetail(pending.tool, pending.args);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/30">
      <div className="w-96 rounded-xl border border-[var(--color-border)] bg-[var(--color-bg)] p-5 shadow-xl">
        <h3 className="mb-2 text-sm font-medium text-[var(--color-text)]">
          确认工具调用
        </h3>
        <p className="mb-1 text-xs text-[var(--color-text-secondary)]">{label}</p>
        {detail && (
          <pre className="mb-3 max-h-32 overflow-auto rounded bg-[var(--color-bg-secondary)] p-2 text-xs text-[var(--color-text)]">
            {detail}
          </pre>
        )}
        <div className="flex justify-end gap-2">
          <button
            onClick={handleDeny}
            disabled={processing}
            className="rounded-lg border border-[var(--color-border)] px-4 py-2 text-xs hover:bg-[var(--color-border)] disabled:opacity-50"
          >
            拒绝
          </button>
          <button
            onClick={handleApprove}
            disabled={processing}
            className="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50"
          >
            批准
          </button>
        </div>
      </div>
    </div>
  );
}

function formatDetail(tool: string, args: Record<string, unknown>): string {
  if (tool === "bash") return (args.command as string) || "";
  if (args.path) return args.path as string;
  return "";
}
