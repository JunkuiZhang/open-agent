/**
 * 消息列表 — 可滚动的消息容器。
 * 助手消息使用 Markdown 渲染，thinking 消息显示可折叠思考过程。
 */
import { useEffect, useRef, useCallback } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Prism as SyntaxHighlighter } from "react-syntax-highlighter";
import { oneDark } from "react-syntax-highlighter/dist/esm/styles/prism";
import { oneLight } from "react-syntax-highlighter/dist/esm/styles/prism";
import type { Components } from "react-markdown";
import { useChatStore } from "../../stores/chatStore";
import type { Message } from "../../types/chat";
import TaskTree from "./TaskTree";
import {
  branchConversation,
  getConversationHistory,
  listConversations,
  getWorkspace,
} from "../../lib/api";

function MarkdownBody({ text }: { text: string }) {
  const theme = useChatStore((s) => s.theme);
  const resolvedDark =
    theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  const syntaxStyle = resolvedDark ? oneDark : oneLight;

  const codeBlock: Components["code"] = ({ className, children, ...props }) => {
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
            style={syntaxStyle}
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

  return (
    <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none prose-pre:bg-transparent prose-pre:p-0">
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={{ code: codeBlock }}>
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
  const activeId = useChatStore((s) => s.activeId);
  const setActiveId = useChatStore((s) => s.setActiveId);
  const setMessages = useChatStore((s) => s.setMessages);
  const setWorkspacePath = useChatStore((s) => s.setWorkspacePath);
  const setStreamBuffer = useChatStore((s) => s.setStreamBuffer);
  const setAgentState = useChatStore((s) => s.setAgentState);
  const setIsGenerating = useChatStore((s) => s.setIsGenerating);
  const refreshSidebar = useChatStore((s) => s.refreshSidebar);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages, streamBuffer]);

  const handleBranch = useCallback(
    async (index: number) => {
      if (!activeId) return;
      try {
        const { conversationId } = await branchConversation(activeId, index);
        // 加载新分支的消息
        const history = await getConversationHistory(conversationId);
        // 加载新分支的工作空间
        const ws = await getWorkspace(conversationId);
        setWorkspacePath(ws);
        // 切换到新分支
        setStreamBuffer("");
        setAgentState("idle");
        setIsGenerating(false);
        setMessages(history);
        setActiveId(conversationId);
        // 刷新侧边栏
        refreshSidebar();
      } catch (e) {
        console.error("创建分支失败：", e);
      }
    },
    [activeId, setActiveId, setMessages, setWorkspacePath, setStreamBuffer, setAgentState, setIsGenerating, refreshSidebar],
  );

  const renderMessages = () => {
    const elements: React.ReactNode[] = [];
    let currentTools: Message[] = [];

    const flushTools = (isHistorical: boolean) => {
      if (currentTools.length === 0) return;

      const allTools = currentTools.filter(m => m.role === 'tool');
      const thinkingMsg = currentTools.find(m => m.role === 'thinking');
      const thinkingMs = thinkingMsg?.thinkingDurationMs;

      // 按 intent 边界将工具切成子组：
      // 每当一个工具带有 intent，它标志着一个新的"意图段落 + 工具组"
      type ToolGroup = { intent?: string; tools: Message[] };
      const groups: ToolGroup[] = [];

      for (const tool of allTools) {
        if (tool.intent) {
          // 新段落：先输出意图文本，再开始新的工具组
          groups.push({ intent: tool.intent, tools: [tool] });
        } else if (groups.length > 0) {
          // 追加到当前组
          groups[groups.length - 1].tools.push(tool);
        } else {
          // 首批没有 intent 的工具
          groups.push({ tools: [tool] });
        }
      }

      // 渲染：思考标签只在第一组之前显示
      groups.forEach((group, gIdx) => {
        // 意图文本 → 作为独立的对话段落
        if (group.intent) {
          elements.push(
            <div key={`intent-${group.tools[0].id}`} className="mb-2 flex justify-start">
              <div className="max-w-[85%] px-2 py-1 text-sm w-full">
                <MarkdownBody text={group.intent} />
              </div>
            </div>
          );
        }

        // 工具卡片组
        elements.push(
          <TaskTree
            key={`tools-${group.tools[0].id}`}
            tools={group.tools}
            isHistorical={isHistorical}
            agentState={agentState}
            thinkingDurationMs={gIdx === 0 ? thinkingMs : undefined}
          />
        );
      });

      currentTools = [];
    };

    messages.forEach((msg, index) => {
      const isCurrentTurn = isGenerating && index >= messages.map(m => m.role).lastIndexOf("user");
      const isLastMessage = index === messages.length - 1;

      if (msg.role === "thinking" || msg.role === "tool") {
        currentTools.push(msg);
      } else {
        // 工具在当前轮次结束后即折叠（进入 responding/done 状态时）
        // 不再等到整个生成流程结束
        const isTurnDone = !isCurrentTurn || agentState === "responding" || agentState === "done";
        flushTools(isTurnDone);

        elements.push(
          <div
            key={msg.id}
            className={`mb-4 flex ${msg.role === "user" ? "justify-end" : "justify-start"}`}
          >
            <div
              className={`group relative max-w-[85%] text-sm ${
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

              {/* 分支按钮：悬停显示，当前正在生成的消息不显示 */}
              {!isCurrentTurn && !isLastMessage && (msg.role === "user" || msg.role === "assistant") && (
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    handleBranch(index);
                  }}
                  className={`absolute opacity-0 group-hover:opacity-100 transition-opacity p-1 rounded hover:bg-black/10 dark:hover:bg-white/10 text-[var(--color-text-secondary)] hover:text-[var(--color-accent)] ${
                    msg.role === "user" ? "-left-8 top-1/2 -translate-y-1/2" : "-right-8 top-1"
                  }`}
                  title="从此处创建分支"
                >
                  <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" strokeWidth={1.5}>
                    <circle cx="6" cy="6" r="2" />
                    <circle cx="18" cy="12" r="2" />
                    <circle cx="6" cy="18" r="2" />
                    <path d="M6 8v8" />
                    <path d="M16 12H8" strokeLinecap="round" />
                    <path d="M16 12a4 4 0 0 1 4-4" strokeLinecap="round" />
                  </svg>
                </button>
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

  const messageElements = renderMessages();

  return (
    <div className="flex-1 overflow-y-auto px-4 py-4">
      {messageElements}

      {/* 流式输出 — 工具执行中不显示（过渡文本会被 tool_call 捕获进 TaskTree） */}
      {isGenerating && streamBuffer && agentState !== "executing" && agentState !== "executing_tool" && (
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
