/**
 * 工具审批对话框 — edit 模式下对非只读工具弹出确认。
 */
import { useState } from "react";
import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool } from "../../lib/api";
import { toolLabel } from "../../lib/toolLabels";
import type { CommandRisk } from "../../types/chat";

export default function ApprovalDialog() {
  const { pendingApprovals, removePendingApproval, setPermissionMode, updateLatestApproval } = useChatStore();
  const [processing, setProcessing] = useState(false);
  const [openDropdown, setOpenDropdown] = useState(false);

  const pending = pendingApprovals.find((a) => !a.diff);

  const doApprove = async (switchToAuto: boolean) => {
    if (!pending || processing) return;
    setProcessing(true);
    setOpenDropdown(false);
    try {
      if (switchToAuto) setPermissionMode("auto");
      await approveTool();
      updateLatestApproval(pending.tool, approvalTarget(pending.args), "approved");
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
      updateLatestApproval(pending.tool, approvalTarget(pending.args), "denied");
    } finally {
      removePendingApproval(pending.tool, pending.args);
      setProcessing(false);
    }
  };

  if (!pending) return null;

  const label = toolLabel(pending.tool);
  const detail = formatDetail(pending.tool, pending.args);
  const risk = pending.tool === "bash" ? pending.args.risk : undefined;

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center bg-black/30" onClick={() => setOpenDropdown(false)}>
      <div className="w-96 rounded-xl border border-[var(--color-border)] bg-[var(--color-bg)] p-5 shadow-xl" onClick={(e) => e.stopPropagation()}>
        <h3 className="mb-2 text-sm font-medium text-[var(--color-text)]">
          确认工具调用
        </h3>
        <p className="mb-1 text-xs text-[var(--color-text-secondary)]">{label}</p>
        {detail && (
          <pre className="mb-3 max-h-32 overflow-auto rounded bg-[var(--color-bg-secondary)] p-2 text-xs text-[var(--color-text)]">
            {detail}
          </pre>
        )}
        {risk && <RiskSummary risk={risk} />}
        <div className="flex justify-end gap-2">
          <button
            onClick={handleDeny}
            disabled={processing}
            className="rounded-lg border border-[var(--color-border)] px-4 py-2 text-xs hover:bg-[var(--color-border)] disabled:opacity-50"
          >
            拒绝
          </button>
          <div className="relative">
            <div className="flex">
              <button
                onClick={() => doApprove(false)}
                disabled={processing}
                className="rounded-l-lg bg-[var(--color-accent)] px-4 py-2 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50"
              >
                批准
              </button>
              <button
                onClick={() => setOpenDropdown(!openDropdown)}
                disabled={processing}
                className="rounded-r-lg bg-[var(--color-accent)] px-1.5 py-2 text-xs font-medium text-white hover:opacity-90 disabled:opacity-50 border-l border-white/20"
              >
                <svg className={`w-3 h-3 transition-transform ${openDropdown ? "rotate-180" : ""}`} fill="none" stroke="currentColor" viewBox="0 0 24 24"><path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M19 9l-7 7-7-7" /></svg>
              </button>
            </div>
            {openDropdown && (
              <div className="absolute top-full right-0 mt-1 w-48 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] shadow-lg z-[70]">
                <button
                  onClick={() => doApprove(true)}
                  className="w-full rounded-lg px-3 py-2 text-left text-xs text-[var(--color-text)] hover:bg-green-50 dark:hover:bg-green-900/20 transition-colors"
                >
                  <div className="font-medium">切换到 Auto 并批准</div>
                  <div className="text-[10px] text-[var(--color-text-secondary)] mt-0.5">后续工具自动执行，不再弹出此对话框</div>
                </button>
              </div>
            )}
          </div>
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

function approvalTarget(args: Record<string, unknown>): string {
  return String(args.path ?? args.command ?? args.pattern ?? "");
}

function RiskSummary({ risk }: { risk: CommandRisk }) {
  const tone =
    risk.level === "high"
      ? "border-red-500/40 bg-red-500/10 text-red-700 dark:text-red-300"
      : risk.level === "medium"
        ? "border-amber-500/40 bg-amber-500/10 text-amber-700 dark:text-amber-300"
        : "border-[var(--color-border)] bg-[var(--color-bg-secondary)] text-[var(--color-text-secondary)]";

  return (
    <div className={`mb-3 rounded-lg border p-2 text-xs ${tone}`}>
      <div className="mb-1 flex items-center justify-between gap-2">
        <span className="font-medium">{riskLevelLabel(risk.level)}</span>
        <span>{strategyLabel(risk.strategy)}</span>
      </div>
      <ul className="space-y-1">
        {risk.reasons.map((reason) => (
          <li key={reason}>{reason}</li>
        ))}
      </ul>
    </div>
  );
}

function riskLevelLabel(level: CommandRisk["level"]): string {
  if (level === "high") return "高风险";
  if (level === "medium") return "中风险";
  return "低风险";
}

function strategyLabel(strategy: CommandRisk["strategy"]): string {
  if (strategy === "deny") return "建议拒绝";
  if (strategy === "ask") return "建议确认";
  return "可自动执行";
}
