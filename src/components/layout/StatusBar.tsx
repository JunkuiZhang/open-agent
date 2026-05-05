/**
 * 底部状态栏 — Agent 状态指示、当前模型。
 */
import { useChatStore } from "../../stores/chatStore";

const STATE_LABELS: Record<string, string> = {
  idle: "就绪",
  thinking: "思考中...",
  executing_tool: "执行工具中...",
  responding: "生成回复中...",
  done: "完成",
  error: "错误",
};

export default function StatusBar() {
  const { agentState, isGenerating, workspacePath } = useChatStore();

  return (
    <div className="flex h-7 items-center justify-between border-t border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-4 text-xs text-[var(--color-text-secondary)]">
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
        <span>deepseek-chat</span>
      </div>
    </div>
  );
}
