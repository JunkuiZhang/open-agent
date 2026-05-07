import { useChatStore } from "../../stores/chatStore";
import { approveTool, denyTool } from "../../lib/api";

export default function DiffCanvas() {
  const { rightPanelOpen, setRightPanelOpen, pendingApprovals, removePendingApproval } = useChatStore();

  const diffApprovals = pendingApprovals.filter(a => a.diff);

  if (!rightPanelOpen || diffApprovals.length === 0) {
    return null;
  }

  // 目前仅展示第一个 pending 的 diff
  const edit = diffApprovals[0];

  const handleAccept = async () => {
    try {
      removePendingApproval(edit.tool, edit.args);
      await approveTool();
    } catch (e) {
      console.error("Failed to apply edit:", e);
      alert("Failed to apply edit: " + String(e));
    }
  };

  const handleReject = async () => {
    try {
      removePendingApproval(edit.tool, edit.args);
      await denyTool();
    } catch (e) {
      console.error("Failed to reject edit:", e);
    }
  };

  return (
    <aside className="flex w-96 flex-col border-l border-[var(--color-border)] bg-[var(--color-bg)] shadow-xl z-20">
      <div className="flex items-center justify-between border-b border-[var(--color-border)] p-3">
        <h3 className="text-sm font-bold">提议的修改</h3>
        <button
          onClick={() => setRightPanelOpen(false)}
          className="rounded p-1 hover:bg-black/5 dark:hover:bg-white/5 transition-colors"
        >
          ✕
        </button>
      </div>
      
      <div className="flex-1 overflow-y-auto p-4 text-sm font-mono whitespace-pre-wrap">
        <div className="mb-2 text-xs text-[var(--color-text-secondary)]">
          {edit.args.path as string || "未知文件"}
        </div>
        
        {/* TODO: 替换为真实的 react-diff-viewer */}
        <div className="rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] p-2">
          <div className="text-red-500 line-through opacity-70 mb-2">{edit.diff?.original}</div>
          <div className="text-green-600 dark:text-green-400">{edit.diff?.new}</div>
        </div>
      </div>

      <div className="flex gap-2 border-t border-[var(--color-border)] p-4 bg-[var(--color-bg-secondary)]">
        <button
          onClick={handleReject}
          className="flex-1 rounded-lg border border-red-500/50 bg-red-500/10 py-2 text-sm font-medium text-red-600 transition-colors hover:bg-red-500/20"
        >
          拒绝 (Reject)
        </button>
        <button
          onClick={handleAccept}
          className="flex-1 rounded-lg bg-[var(--color-accent)] py-2 text-sm font-medium text-white transition-opacity hover:opacity-90"
        >
          接受 (Accept)
        </button>
      </div>
    </aside>
  );
}
