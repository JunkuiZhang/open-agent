/**
 * 消息列表 — 可滚动的消息容器。
 * 助手消息使用 Markdown 渲染。
 */
import { useEffect, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Prism as SyntaxHighlighter } from "react-syntax-highlighter";
import { oneDark } from "react-syntax-highlighter/dist/esm/styles/prism";
import type { Components } from "react-markdown";
import { useChatStore } from "../../stores/chatStore";
import type { Message } from "../../types/chat";

/** 代码块组件（带语法高亮 + 复制按钮） */
const CodeBlock: Components["code"] = ({ className, children, ...props }) => {
  const match = /language-(\w+)/.exec(className || "");
  const codeStr = String(children).replace(/\n$/, "");

  if (match) {
    return (
      <div className="my-2 overflow-hidden rounded-lg border border-[var(--color-border)]">
        <div className="flex items-center justify-between bg-[var(--color-bg-secondary)] px-3 py-1 text-xs text-[var(--color-text-secondary)]">
          <span>{match[1]}</span>
          <button
            onClick={() => navigator.clipboard.writeText(codeStr)}
            className="hover:text-[var(--color-accent)] transition-colors"
          >
            复制
          </button>
        </div>
        <SyntaxHighlighter
          style={oneDark}
          language={match[1]}
          PreTag="div"
          customStyle={{ margin: 0, borderRadius: 0, fontSize: "0.8rem" }}
        >
          {codeStr}
        </SyntaxHighlighter>
      </div>
    );
  }

  return (
    <code
      className="rounded bg-[var(--color-bg-secondary)] px-1 py-0.5 text-xs font-mono text-[var(--color-accent)]"
      {...props}
    >
      {children}
    </code>
  );
};

/** 消息内容渲染 */
function MessageContent({ text, isUser }: { text: string; isUser?: boolean }) {
  if (isUser) {
    return <div className="whitespace-pre-wrap">{text}</div>;
  }

  return (
    <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none prose-pre:bg-transparent prose-pre:p-0">
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{ code: CodeBlock }}
      >
        {text}
      </ReactMarkdown>
    </div>
  );
}

export default function MessageList({
  messages,
  isGenerating,
}: {
  messages: Message[];
  isGenerating: boolean;
}) {
  const bottomRef = useRef<HTMLDivElement>(null);
  const streamBuffer = useChatStore((s) => s.streamBuffer);
  const reasoningBuffer = useChatStore((s) => s.reasoningBuffer);
  const reasoningStartTime = useChatStore((s) => s.reasoningStartTime);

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
            className={`max-w-[85%] rounded-xl px-4 py-3 text-sm ${
              msg.role === "user"
                ? "bg-[var(--color-accent)] text-white"
                : msg.role === "tool"
                  ? "bg-[var(--color-tool-call)] text-[var(--color-text)]"
                  : "bg-[var(--color-border)] text-[var(--color-text)]"
            }`}
          >
            {msg.role === "tool" ? (
              <div className="flex items-center gap-2 text-xs">
                <span
                  className={`inline-block h-2 w-2 rounded-full ${
                    msg.content.includes("— 完成")
                      ? "bg-green-400"
                      : msg.content.includes("— 失败")
                        ? "bg-red-400"
                        : "animate-pulse bg-yellow-400"
                  }`}
                />
                <span>{msg.content}</span>
              </div>
            ) : (
              <MessageContent
                text={msg.content}
                isUser={msg.role === "user"}
              />
            )}
          </div>
        </div>
      ))}

      {/* 流式输出中 */}
      {isGenerating && streamBuffer && (
        <div className="mb-4 flex justify-start">
          <div className="max-w-[85%] rounded-xl bg-[var(--color-border)] px-4 py-3 text-sm">
            <MessageContent text={streamBuffer} />
            <span className="inline-block h-4 w-0.5 animate-pulse bg-[var(--color-accent)] align-middle" />
          </div>
        </div>
      )}

      {/* 思考/推理区域：可折叠展示 DeepSeek thinking 内容 */}
      {isGenerating && !streamBuffer && (
        <ThinkingSection
          reasoningBuffer={reasoningBuffer}
          reasoningStartTime={reasoningStartTime}
        />
      )}

      {/* 思考完成后（已开始输出 token），显示可折叠的"已思考 Xs" */}
      {isGenerating && streamBuffer && reasoningBuffer && (
        <ThinkingSection
          reasoningBuffer={reasoningBuffer}
          reasoningStartTime={reasoningStartTime}
        />
      )}

      <div ref={bottomRef} />
    </div>
  );
}

/** 可折叠的思考区域 */
function ThinkingSection({
  reasoningBuffer,
  reasoningStartTime,
}: {
  reasoningBuffer: string;
  reasoningStartTime: number | null;
}) {
  const [expanded, setExpanded] = useState(false);
  const streamBuffer = useChatStore((s) => s.streamBuffer);

  const elapsed = reasoningStartTime
    ? `${((Date.now() - reasoningStartTime) / 1000).toFixed(1)}s`
    : null;

  if (!reasoningBuffer) {
    return (
      <div className="mb-4 flex justify-start">
        <div className="rounded-xl bg-[var(--color-border)] px-4 py-3 text-sm text-[var(--color-text-secondary)]">
          思考中...
        </div>
      </div>
    );
  }

  return (
    <div className="mb-4 flex justify-start">
      <div className="max-w-[85%] rounded-xl bg-[var(--color-border)] text-sm">
        <button
          onClick={() => setExpanded(!expanded)}
          className="flex w-full items-center gap-2 px-4 py-2 text-left text-xs text-[var(--color-text-secondary)] hover:text-[var(--color-text)] transition-colors"
        >
          <span className="text-[10px]">{expanded ? "▼" : "▶"}</span>
          {reasoningStartTime && streamBuffer ? (
            <span>已思考 {elapsed}</span>
          ) : (
            <span>思考中{elapsed ? ` (${elapsed})` : "..."}</span>
          )}
        </button>
        {expanded && (
          <div className="border-t border-[var(--color-bg)] px-4 py-2 text-xs whitespace-pre-wrap text-[var(--color-text-secondary)] max-h-48 overflow-y-auto">
            {reasoningBuffer}
          </div>
        )}
      </div>
    </div>
  );
}
