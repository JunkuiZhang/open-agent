/**
 * 消息列表 — 可滚动的消息容器。
 */
import { useEffect, useRef } from "react";
import { useChatStore } from "../../stores/chatStore";
import type { Message } from "../../types/chat";

export default function MessageList({
  messages,
  isGenerating,
}: {
  messages: Message[];
  isGenerating: boolean;
}) {
  const bottomRef = useRef<HTMLDivElement>(null);
  const streamBuffer = useChatStore((s) => s.streamBuffer);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, streamBuffer]);

  return (
    <div className="flex-1 overflow-y-auto px-4 py-4">
      {messages.map((msg) => (
        <div
          key={msg.id}
          className={`mb-4 flex ${msg.role === "user" ? "justify-end" : "justify-start"}`}
        >
          <div
            className={`max-w-[80%] rounded-xl px-4 py-3 text-sm leading-relaxed ${
              msg.role === "user"
                ? "bg-[var(--color-accent)] text-white"
                : msg.role === "tool"
                  ? "bg-[var(--color-tool-call)] text-[var(--color-text)]"
                  : "bg-[var(--color-border)] text-[var(--color-text)]"
            }`}
          >
            {msg.role === "tool" ? (
              <details className="cursor-pointer">
                <summary className="text-xs opacity-70">工具执行结果</summary>
                <pre className="mt-1 max-h-48 overflow-auto text-xs whitespace-pre-wrap">
                  {msg.content}
                </pre>
              </details>
            ) : (
              <div className="whitespace-pre-wrap">{msg.content}</div>
            )}
          </div>
        </div>
      ))}

      {/* 流式输出中 */}
      {isGenerating && streamBuffer && (
        <div className="mb-4 flex justify-start">
          <div className="max-w-[80%] rounded-xl bg-[var(--color-border)] px-4 py-3 text-sm leading-relaxed">
            <div className="whitespace-pre-wrap">
              {streamBuffer}
              <span className="inline-block h-4 w-0.5 animate-pulse bg-current align-middle" />
            </div>
          </div>
        </div>
      )}

      {/* 思考指示器 */}
      {isGenerating && !streamBuffer && (
        <div className="mb-4 flex justify-start">
          <div className="rounded-xl bg-[var(--color-border)] px-4 py-3 text-sm text-[var(--color-text-secondary)]">
            思考中...
          </div>
        </div>
      )}

      <div ref={bottomRef} />
    </div>
  );
}
