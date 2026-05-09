import { useChatStore } from "../../stores/chatStore";

export default function ContextRadar() {
  const activeContext = useChatStore((s) => s.activeContext);

  return (
    <div className="flex-1 overflow-y-auto px-2 py-2">
      {activeContext.length === 0 ? (
        <div className="p-4 text-center text-xs text-[var(--color-text-secondary)]">
          暂无上下文信息
        </div>
      ) : (
        activeContext.map((file) => (
          <div
            key={file.path}
            className="group mb-1 cursor-default rounded-lg px-3 py-2 text-sm transition-colors hover:bg-black/5 dark:hover:bg-white/5"
          >
            <div className="flex items-center justify-between">
              <span className="truncate text-[var(--color-text)]" title={file.path}>
                {file.path.split("/").pop()}
              </span>
            </div>
            <div className="mt-0.5 text-[10px] text-[var(--color-text-secondary)] font-mono">
              {file.tokens ? `${file.tokens} tokens` : "Loaded"}
            </div>
          </div>
        ))
      )}
    </div>
  );
}
