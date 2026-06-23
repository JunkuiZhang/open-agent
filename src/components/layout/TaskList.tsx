import { useCallback, useEffect, useState } from "react";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import { getTasks } from "../../lib/api";
import { useChatStore } from "../../stores/chatStore";
import type { Task } from "../../types/chat";

const STATUS_ICON: Record<string, string> = {
  "in-progress": "🔄",
  "completed": "✅",
  "not-started": "⬜",
};

export default function TaskList() {
  const [tasks, setTasks] = useState<Task[]>([]);

  const workspacePath = useChatStore((s) => s.workspacePath);
  const activeId = useChatStore((s) => s.activeId);
  const lastTodoToolCall = useChatStore((s) => s.lastTodoToolCall);

  const load = useCallback(() => {
    getTasks(activeId ?? undefined).then(setTasks).catch(console.error);
  }, [activeId]);

  useEffect(() => { load(); }, [load]);

  // 工作空间变化时重新加载（可能切换了项目）
  useEffect(() => { load(); }, [workspacePath, load]);

  // 工具执行后刷新
  useTauriEvent("agent:state_changed", (e: { state: string }) => {
    if (e.state === "responding" || e.state === "done") load();
  });
  useTauriEvent("agent:tool_result", () => { load(); });
  useTauriEvent("agent:done", () => { load(); });

  const active = tasks;

  if (active.length === 0) {
    return (
      <div className="flex-1 flex items-center justify-center p-4">
        <div className="text-center text-xs text-[var(--color-text-secondary)]">
          {workspacePath ? (
            <>
              暂无任务
              <div className="mt-1 opacity-60">模型使用 manage_todo_list 工具创建和更新任务</div>
            </>
          ) : (
            <>
              未打开项目
              <div className="mt-1 opacity-60">打开工作空间后，任务将在此显示</div>
            </>
          )}
        </div>
      </div>
    );
  }


  return (
    <div className="flex-1 overflow-y-auto px-4 py-3">
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="text-xs font-semibold text-[var(--color-text)]">当前计划</div>
        {lastTodoToolCall && (
          <div className="text-[10px] text-[var(--color-text-secondary)]">
            {new Date(lastTodoToolCall.timestamp).toLocaleTimeString()} 更新
          </div>
        )}
      </div>
      <div className="space-y-1.5 pl-1 text-[13px]">
        {tasks.map((task) => {
          const isCompleted = task.status === "completed";
          const isInProgress = task.status === "in-progress" || task.status === "in_progress";

          let icon = "⬜";
          if (isCompleted) icon = "✅";
          if (isInProgress) icon = "🔄";

          return (
            <div
              key={task.id}
              className={`flex items-start gap-2 transition-colors ${isInProgress ? "text-amber-500 font-medium" :
                  isCompleted ? "opacity-50 text-[var(--color-text-secondary)]" : "text-[var(--color-text)]"
                }`}
            >
              <span className="shrink-0 mt-0.5 text-xs">{icon}</span>
              <span className={`leading-relaxed ${isCompleted ? "line-through" : ""}`}>
                {task.title}
                {isInProgress && lastTodoToolCall && (
                  <span className="ml-2 rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-[10px] font-normal text-amber-600 dark:text-amber-400">
                    工具更新
                  </span>
                )}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
