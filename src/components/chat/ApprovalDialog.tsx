/**
 * 工具审批对话框 — edit 模式下对非只读工具弹出确认。
 */
import { useState, useEffect } from "react";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import { approveTool, denyTool } from "../../lib/api";

const TOOL_LABELS: Record<string, string> = {
  bash: "执行 Shell 命令",
  write_file: "写入文件",
  edit_file: "编辑文件",
};

interface ApprovalRequest {
  tool: string;
  args: Record<string, unknown>;
}

export default function ApprovalDialog() {
  const [pending, setPending] = useState<ApprovalRequest | null>(null);

  useTauriEvent<ApprovalRequest>("agent:approval_needed", (event) => {
    setPending(event);
  });

  const handleApprove = async () => {
    setPending(null);
    await approveTool();
  };

  const handleDeny = async () => {
    setPending(null);
    await denyTool();
  };

  if (!pending) return null;

  const label = TOOL_LABELS[pending.tool] || pending.tool;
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
            className="rounded-lg border border-[var(--color-border)] px-4 py-2 text-xs hover:bg-[var(--color-border)]"
          >
            拒绝
          </button>
          <button
            onClick={handleApprove}
            className="rounded-lg bg-[var(--color-accent)] px-4 py-2 text-xs font-medium text-white hover:opacity-90"
          >
            批准
          </button>
        </div>
      </div>
    </div>
  );
}

function formatDetail(tool: string, args: Record<string, unknown>): string {
  switch (tool) {
    case "bash":
      return (args.command as string) || "";
    case "write_file":
    case "edit_file":
      return (args.path as string) || "";
    default:
      return JSON.stringify(args, null, 2);
  }
}
