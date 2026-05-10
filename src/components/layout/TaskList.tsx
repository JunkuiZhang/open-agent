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
              <div className="mt-1 opacity-60">模型使用 task_* 工具创建和更新任务</div>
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

  const inProgress = active.filter((t) => t.status === "in-progress" || t.status === "in_progress");
  const pending = active.filter((t) => t.status === "pending" || t.status === "not-started");
  const completed = active.filter((t) => t.status === "completed");

  return (
    <div className="flex-1 overflow-y-auto px-2 py-2 space-y-3">
      {[
        { label: "进行中", items: inProgress, color: "text-amber-500" },
        { label: "待处理", items: pending, color: "text-[var(--color-text-secondary)]" },
        { label: "已完成", items: completed, color: "text-green-500" },
      ]
        .filter((g) => g.items.length > 0)
        .map((group) => (
          <div key={group.label}>
            <div className="px-2 py-1 text-[10px] font-semibold text-[var(--color-text-secondary)] uppercase tracking-wider">
              {group.label} ({group.items.length})
            </div>
            {group.items.map((task) => (
              <div
                key={task.id}
                className={`mb-1 rounded-lg px-3 py-2 text-sm transition-colors ${task.status === "in-progress" ? "bg-amber-500/5 border border-amber-500/20" : task.status === "completed" ? "opacity-50 line-through" : "hover:bg-black/5 dark:hover:bg-white/5"
                  }`}
              >
                <div className="flex items-center gap-1.5">
                  <span className="text-xs">{STATUS_ICON[task.status] || "⬜"}</span>
                  <span className="truncate text-[var(--color-text)] font-medium">{task.title}</span>
                </div>
                {task.description && (
                  <div className="mt-0.5 ml-5 text-[11px] text-[var(--color-text-secondary)] leading-relaxed line-clamp-2">
                    {task.description}
                  </div>
                )}
              </div>
            ))}
          </div>
        ))}
    </div>
  );
}
