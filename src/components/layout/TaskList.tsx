import { useState, useEffect, useCallback } from "react";
import { getTasks } from "../../lib/api";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import type { Task } from "../../types/chat";

const STATUS_ICON: Record<string, string> = {
  completed: "✅",
  in_progress: "🔄",
};

export default function TaskList() {
  const [tasks, setTasks] = useState<Task[]>([]);

  const load = useCallback(() => {
    getTasks().then(setTasks).catch(console.error);
  }, []);

  useEffect(() => { load(); }, [load]);

  // agent:done 时自动刷新（模型可能创建/更新了任务）
  useTauriEvent("agent:done", () => { load(); });

  if (tasks.length === 0) {
    return (
      <div className="flex-1 flex items-center justify-center p-4">
        <div className="text-center text-xs text-[var(--color-text-secondary)]">
          暂无任务
          <div className="mt-1 opacity-60">模型使用 task_create 创建任务后在此显示</div>
        </div>
      </div>
    );
  }

  const pending = tasks.filter((t) => t.status === "pending");
  const inProgress = tasks.filter((t) => t.status === "in_progress");
  const completed = tasks.filter((t) => t.status === "completed");

  return (
    <div className="flex-1 overflow-y-auto px-2 py-2 space-y-3">
      {[{ label: "进行中", items: inProgress }, { label: "待处理", items: pending }, { label: "已完成", items: completed }]
        .filter((g) => g.items.length > 0)
        .map((group) => (
          <div key={group.label}>
            <div className="px-2 py-1 text-[10px] font-semibold text-[var(--color-text-secondary)] uppercase tracking-wider">
              {group.label} ({group.items.length})
            </div>
            {group.items.map((task) => (
              <div
                key={task.id}
                className="mb-1 rounded-lg px-3 py-2 text-sm hover:bg-black/5 dark:hover:bg-white/5 transition-colors"
              >
                <div className="flex items-center gap-1.5">
                  <span className="text-xs">{STATUS_ICON[task.status] || "⬜"}</span>
                  <span className="truncate text-[var(--color-text)]">{task.subject}</span>
                </div>
                <div className="mt-0.5 ml-5 text-[11px] text-[var(--color-text-secondary)] leading-relaxed line-clamp-3">
                  {task.description}
                </div>
              </div>
            ))}
          </div>
        ))}
    </div>
  );
}
