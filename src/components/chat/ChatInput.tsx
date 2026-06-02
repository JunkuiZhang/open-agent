/**
 * 聊天输入区 — 自适应高度的输入框 + 发送/取消按钮。
 * 支持 Slash 命令：输入 "/" 显示命令列表。
 */
import { useState, useRef, useCallback, useEffect, useMemo, type KeyboardEvent } from "react";
import { getCommandNames, getCommand } from "../../lib/slashCommands";
import { listSkills } from "../../lib/api";
import { useChatStore } from "../../stores/chatStore";

interface Props {
  onSend: (content: string) => void;
  onCancel: () => void;
  isGenerating: boolean;
  disabled: boolean;
}

export default function ChatInput({ onSend, onCancel, isGenerating, disabled }: Props) {
  const [input, setInput] = useState("");
  const [showCommands, setShowCommands] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const appendMessage = useChatStore((s) => s.appendMessage);
  const workspacePath = useChatStore((s) => s.workspacePath);

  // 前端命令（有 handler 的才能执行）
  const frontendCommands = useMemo(() => getCommandNames(), []);

  // 后端 skill 名（异步加载，用于补全提示）
  const [skillNames, setSkillNames] = useState<string[]>([]);
  useEffect(() => {
    listSkills().then((skills) => setSkillNames(skills.map((s) => s.name))).catch(() => {});
  }, [workspacePath]);

  // 合并的补全列表：前端命令 + 后端 skills
  const allCommands = useMemo(
    () => [...frontendCommands, ...skillNames.filter((n) => !frontendCommands.includes(n))],
    [frontendCommands, skillNames],
  );

  // 检测 / 前缀，显示命令列表
  const [slashMatch, setSlashMatch] = useState<string>("");

  useEffect(() => {
    const trimmed = input.trimStart();
    if (trimmed.startsWith("/") && !trimmed.includes(" ")) {
      const prefix = trimmed.slice(1).toLowerCase();
      setSlashMatch(prefix);
      setShowCommands(true);
      setSelectedIndex(0);
    } else {
      setShowCommands(false);
    }
  }, [input]);

  // 过滤匹配的命令
  const filteredCommands = allCommands.filter((c) =>
    slashMatch === "" || c.startsWith(slashMatch)
  );

  const executeSlashCommand = useCallback(
    async (commandName: string) => {
      const handler = getCommand(commandName);
      if (!handler) return;

      try {
        // 从 store 读 activeId 而非闭包捕获，避免 stale closure
        const id = useChatStore.getState().activeId;
        const result = await handler(id ?? undefined);
        if (result) {
          // 将命令结果显示为系统消息
          appendMessage({
            id: crypto.randomUUID(),
            role: "user",
            content: `/${commandName}`,
            timestamp: Date.now(),
          });
          appendMessage({
            id: crypto.randomUUID(),
            role: "assistant",
            content: result,
            timestamp: Date.now(),
          });
        }
      } catch (e) {
        console.error(`命令 /${commandName} 执行失败：`, e);
      }

      setInput("");
      setShowCommands(false);
    },
    [appendMessage],
  );

  const handleSend = useCallback(() => {
    const trimmed = input.trim();
    if (!trimmed || isGenerating || disabled) return;

    // 如果是 slash 命令，且匹配到完整命令，则执行命令
    if (trimmed.startsWith("/") && !trimmed.includes(" ")) {
      const commandName = trimmed.slice(1);
      if (frontendCommands.includes(commandName)) {
        executeSlashCommand(commandName);
        return;
      }
    }

    onSend(trimmed);
    setInput("");
    if (textareaRef.current) {
      textareaRef.current.style.height = "auto";
    }
  }, [input, isGenerating, disabled, onSend, frontendCommands, executeSlashCommand]);

  const handleKeyDown = (e: KeyboardEvent) => {
    if (showCommands) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((prev) =>
          prev >= filteredCommands.length - 1 ? 0 : prev + 1,
        );
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((prev) =>
          prev <= 0 ? filteredCommands.length - 1 : prev - 1,
        );
        return;
      }
      if (e.key === "Enter" && filteredCommands.length > 0) {
        e.preventDefault();
        const cmd = filteredCommands[selectedIndex];
        if (cmd) {
          executeSlashCommand(cmd);
        }
        return;
      }
      if (e.key === "Tab") {
        e.preventDefault();
        const cmd = filteredCommands[0]; // Tab 始终补全第一候选项
        if (cmd) {
          setInput(`/${cmd} `);
          setShowCommands(false);
          // 将光标移到末尾并聚焦
          requestAnimationFrame(() => {
            const el = textareaRef.current;
            if (el) {
              el.focus();
              el.setSelectionRange(el.value.length, el.value.length);
            }
          });
        }
        return;
      }
      if (e.key === "Escape") {
        setShowCommands(false);
        return;
      }
    }

    if (e.key === "Enter" && !e.shiftKey && !showCommands) {
      e.preventDefault();
      handleSend();
    }
  };

  const handleInput = () => {
    const el = textareaRef.current;
    if (el) {
      el.style.height = "auto";
      el.style.height = `${Math.min(el.scrollHeight, 200)}px`;
    }
  };

  return (
    <div className="relative bg-[var(--color-bg)] p-4 pt-2">
      {/* 命令提示下拉 */}
      {showCommands && filteredCommands.length > 0 && (
        <div className="absolute bottom-full left-4 mb-2 w-64 overflow-hidden rounded-xl border border-[var(--color-border)] bg-[var(--color-bg)] p-1 shadow-xl">
          {filteredCommands.map((cmd, i) => (
            <button
              key={cmd}
              onClick={() => executeSlashCommand(cmd)}
              className={`w-full rounded-lg px-3 py-2 text-left text-sm transition-colors ${
                i === selectedIndex
                  ? "bg-black/5 dark:bg-white/10 font-medium text-[var(--color-text)]"
                  : "text-[var(--color-text-secondary)] hover:bg-black/5 dark:hover:bg-white/5 hover:text-[var(--color-text)]"
              }`}
            >
              <span className="font-mono">/{cmd}</span>
            </button>
          ))}
        </div>
      )}

      <div className="flex flex-col rounded-xl border border-[var(--color-border)] bg-[var(--color-bg-secondary)] p-2 shadow-sm transition-all focus-within:border-[var(--color-accent)] focus-within:ring-1 focus-within:ring-[var(--color-accent)]">
        <textarea
          ref={textareaRef}
          value={input}
          onChange={(e) => {
            setInput(e.target.value);
            handleInput();
          }}
          onKeyDown={handleKeyDown}
          placeholder="输入消息... (/ 查看命令)"
          disabled={disabled}
          rows={1}
          className="max-h-64 min-h-[44px] w-full resize-none bg-transparent px-2 py-2 text-sm outline-none disabled:opacity-50"
        />
        <div className="flex items-center justify-between px-2 pt-1 pb-1">
          <div className="text-[10px] text-[var(--color-text-secondary)] opacity-70 hidden sm:block">
            <span className="font-mono">Enter</span> 发送, <span className="font-mono">Shift+Enter</span> 换行
          </div>
          <div className="flex-1 sm:hidden"></div>
          {isGenerating ? (
            <button
              onClick={onCancel}
              className="rounded bg-red-500/10 px-4 py-1.5 text-xs font-medium text-red-600 transition-colors hover:bg-red-500/20"
            >
              取消
            </button>
          ) : (
            <button
              onClick={handleSend}
              disabled={!input.trim() || disabled}
              className="rounded bg-[var(--color-accent)] px-4 py-1.5 text-xs font-medium text-white transition-opacity hover:opacity-90 disabled:opacity-40"
            >
              发送
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
