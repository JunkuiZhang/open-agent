/**
 * 消息列表 — 可滚动的消息容器。
 * 助手消息使用 Markdown 渲染，thinking 消息显示可折叠思考过程。
 */
import { useEffect, useRef } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Prism as SyntaxHighlighter } from "react-syntax-highlighter";
import { oneDark } from "react-syntax-highlighter/dist/esm/styles/prism";
import type { Components } from "react-markdown";
import { useChatStore } from "../../stores/chatStore";
import type { Message } from "../../types/chat";
import TaskTree from "./TaskTree";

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
    <code className="rounded bg-[var(--color-bg-secondary)] px-1 py-0.5 text-xs font-mono text-[var(--color-accent)]" {...props}>
      {children}
    </code>
  );
};

function MarkdownBody({ text }: { text: string }) {
  return (
    <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none prose-pre:bg-transparent prose-pre:p-0">
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={{ code: CodeBlock }}>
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
  const agentState = useChatStore((s) => s.agentState);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, streamBuffer]);

  const renderMessages = () => {
    const elements: React.ReactNode[] = [];
    let currentTools: Message[] = [];

    const flushTools = (isHistorical: boolean) => {
      if (currentTools.length > 0) {
        elements.push(
          <TaskTree
            key={`tools-${currentTools[0].id}`}
            tools={currentTools.filter(m => m.role === 'tool')}
            isHistorical={isHistorical}
            agentState={agentState}
          />
        );
        currentTools = [];
      }
    };

    messages.forEach((msg, index) => {
      const isCurrentTurn = isGenerating && index >= messages.map(m => m.role).lastIndexOf("user");

      if (msg.role === "thinking" || msg.role === "tool") {
        currentTools.push(msg);
      } else {
        // flush tools for the previous turn
        flushTools(!isCurrentTurn);
        
        elements.push(
          <div
            key={msg.id}
            className={`mb-4 flex ${msg.role === "user" ? "justify-end" : "justify-start"}`}
          >
            <div
              className={`max-w-[85%] text-sm ${
                msg.role === "user"
                  ? "rounded-2xl bg-[var(--color-user-msg)] px-5 py-3 text-[var(--color-text)] border border-[var(--color-border)]/50 shadow-sm"
                  : "px-2 py-1 text-[var(--color-text)] w-full"
              }`}
            >
              {msg.role === "user" ? (
                <div className="whitespace-pre-wrap">{msg.content}</div>
              ) : (
                <MarkdownBody text={msg.content} />
              )}
            </div>
          </div>
        );
      }
    });

    // 还有未处理的 tools（说明在生成中，或者 assistant 尚未回复）
    if (currentTools.length > 0) {
       const isHistorical = isGenerating ? (agentState === "responding" || agentState === "done") : true;
       flushTools(isHistorical);
    } else if (isGenerating && agentState !== "idle") {
       // 虽然没有 tools，但是处于生成状态，展示当前的 TaskTree 占位
       const isHistorical = (agentState === "responding" || agentState === "done");
       elements.push(
          <TaskTree 
             key="current-tree-empty" 
             tools={[]} 
             isHistorical={isHistorical} 
             agentState={agentState} 
          />
       );
    }

    return elements;
  };

  return (
    <div className="flex-1 overflow-y-auto px-4 py-4">
      {renderMessages()}

      {/* 流式输出 */}
      {isGenerating && streamBuffer && (
        <div className="mb-4 flex justify-start">
          <div className="max-w-[85%] px-2 py-1 text-sm w-full">
            <MarkdownBody text={streamBuffer} />
            <span className="inline-block h-4 w-1.5 animate-pulse bg-[var(--color-accent)] align-middle ml-1" />
          </div>
        </div>
      )}

      <div ref={bottomRef} />
    </div>
  );
}
