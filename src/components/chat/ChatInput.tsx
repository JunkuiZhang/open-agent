/**
 * 聊天输入区 — 自适应高度的输入框 + 发送/取消按钮。
 * 支持 Slash 命令：输入 "/" 显示命令列表。
 */
import { useState, useRef, useCallback, useEffect, type KeyboardEvent } from "react";
import { getCommandNames, getCommand } from "../../lib/slashCommands";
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
  const activeId = useChatStore((s) => s.activeId);

  // 检测 / 前缀，显示命令列表
  const [slashMatch, setSlashMatch] = useState<string>("");
  const commands = getCommandNames();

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
  const filteredCommands = commands.filter((c) =>
    slashMatch === "" || c.startsWith(slashMatch)
  );

  const executeSlashCommand = useCallback(
    async (commandName: string) => {
      const handler = getCommand(commandName);
      if (!handler) return;

      try {
        const result = await handler(activeId ?? undefined);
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
      if (commands.includes(commandName)) {
        executeSlashCommand(commandName);
        return;
      }
    }

    onSend(trimmed);
    setInput("");
    if (textareaRef.current) {
      textareaRef.current.style.height = "auto";
    }
  }, [input, isGenerating, disabled, onSend, commands, executeSlashCommand]);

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
      if (e.key === "Tab" || (e.key === "Enter" && filteredCommands.length > 0)) {
        e.preventDefault();
        const cmd = filteredCommands[selectedIndex];
        if (cmd) {
          executeSlashCommand(cmd);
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
    <div className="relative border-t border-[var(--color-border)] bg-[var(--color-bg)] p-4">
      {/* 命令提示下拉 */}
      {showCommands && filteredCommands.length > 0 && (
        <div className="absolute bottom-full left-4 right-4 mb-1 rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] shadow-lg">
          {filteredCommands.map((cmd, i) => (
            <button
              key={cmd}
              onClick={() => executeSlashCommand(cmd)}
              className={`w-full px-4 py-2 text-left text-sm ${
                i === selectedIndex
                  ? "bg-[var(--color-accent)] text-white"
                  : "hover:bg-[var(--color-border)] text-[var(--color-text)]"
              }`}
            >
              <span className="font-mono font-medium">/{cmd}</span>
            </button>
          ))}
        </div>
      )}

      <div className="flex items-end gap-2">
        <textarea
          ref={textareaRef}
          value={input}
          onChange={(e) => {
            setInput(e.target.value);
            handleInput();
          }}
          onKeyDown={handleKeyDown}
          placeholder="输入消息... (/ 查看命令，Enter 发送，Shift+Enter 换行)"
          disabled={disabled}
          rows={1}
          className="flex-1 resize-none rounded-lg border border-[var(--color-border)] bg-[var(--color-bg-secondary)] px-4 py-2.5 text-sm outline-none focus:border-[var(--color-accent)] disabled:opacity-50"
        />
        {isGenerating ? (
          <button
            onClick={onCancel}
            className="rounded-lg bg-red-500 px-5 py-2.5 text-sm font-medium text-white hover:bg-red-600 transition-colors"
          >
            取消
          </button>
        ) : (
          <button
            onClick={handleSend}
            disabled={!input.trim() || disabled}
            className="rounded-lg bg-[var(--color-accent)] px-5 py-2.5 text-sm font-medium text-white hover:opacity-90 disabled:opacity-40 transition-opacity"
          >
            发送
          </button>
        )}
      </div>
    </div>
  );
}
