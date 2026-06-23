/**
 * 消息列表 — 可滚动的消息容器。
 * 助手消息使用 Markdown 渲染，thinking 消息显示可折叠思考过程。
 */
import { useEffect, useRef, useCallback, useMemo } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { Prism as SyntaxHighlighter } from "react-syntax-highlighter";
import { oneDark } from "react-syntax-highlighter/dist/esm/styles/prism";
import { oneLight } from "react-syntax-highlighter/dist/esm/styles/prism";
import type { Components } from "react-markdown";
import { useShallow } from "zustand/react/shallow";
import { useChatStore } from "../../stores/chatStore";
import type { FileChangeRecord, Message } from "../../types/chat";
import TaskTree from "./TaskTree";
import {
  branchConversation,
  getConversationHistory,
  getWorkspace,
} from "../../lib/api";

function MarkdownBody({ text }: { text: string }) {
  const theme = useChatStore((s) => s.theme);
  const resolvedDark = useMemo(
    () =>
      theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches),
    [theme],
  );
  const syntaxStyle = resolvedDark ? oneDark : oneLight;

  const codeBlock: Components["code"] = useMemo(
    () =>
      ({ className, children, ...props }) => {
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
          <code
            className="rounded bg-[var(--color-bg-secondary)] px-1 py-0.5 text-xs font-mono text-[var(--color-accent)]"
            {...props}
          >
            {children}
          </code>
        );
      },
    [syntaxStyle],
  );

  const components = useMemo(() => ({ code: codeBlock }), [codeBlock]);

  return (
    <div className="prose prose-sm max-w-none prose-headings:text-[var(--color-text)] prose-p:text-[var(--color-text)] prose-strong:text-[var(--color-text)] prose-a:text-[var(--color-accent)] prose-code:before:content-none prose-code:after:content-none prose-pre:bg-transparent prose-pre:p-0">
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>
        {text}
      </ReactMarkdown>
    </div>
  );
}

function formatFileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function FileChangeSummary({ changes }: { changes: FileChangeRecord[] }) {
  const { setActiveFileChange, setRightPanelOpen } = useChatStore(
    useShallow((s) => ({
      setActiveFileChange: s.setActiveFileChange,
      setRightPanelOpen: s.setRightPanelOpen,
    })),
  );

  if (changes.length === 0) return null;

  return (
    <div className="mt-3 border-t border-[var(--color-border)]/70 pt-2">
      <div className="mb-1 text-[11px] font-medium text-[var(--color-text-secondary)]">
        文件改动
      </div>
      <div className="flex flex-col gap-1">
        {changes.map((change) => (
          <button
            key={`${change.tool_call_id}:${change.path}`}
            type="button"
            onClick={() => {
              setActiveFileChange(change);
              setRightPanelOpen(true);
            }}
            className="flex min-w-0 items-center justify-between gap-3 rounded-md px-2 py-1.5 text-left text-xs hover:bg-[var(--color-bg-secondary)]"
            title="查看 Diff"
          >
            <span className="min-w-0">
              <span className="block truncate font-medium text-[var(--color-text)]">
                {formatFileName(change.path)}
              </span>
              <span className="block truncate text-[11px] text-[var(--color-text-secondary)]">
                {change.path}
              </span>
            </span>
            <span className="flex shrink-0 items-center gap-2 font-mono text-[11px]">
              <span className="text-green-600">+{change.added_lines}</span>
              <span className="text-red-600">-{change.removed_lines}</span>
            </span>
          </button>
        ))}
      </div>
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
  const scrollContainerRef = useRef<HTMLDivElement>(null);
  const isNearBottom = useRef(true);

  const {
    streamBuffer,
    activeId,
    setActiveId,
    setMessages,
    setWorkspacePath,
    setStreamBuffer,
    setAgentState,
    setIsGenerating,
    refreshSidebar,
  } = useChatStore(
    useShallow((s) => ({
      streamBuffer: s.streamBuffer,
      activeId: s.activeId,
      setActiveId: s.setActiveId,
      setMessages: s.setMessages,
      setWorkspacePath: s.setWorkspacePath,
      setStreamBuffer: s.setStreamBuffer,
      setAgentState: s.setAgentState,
      setIsGenerating: s.setIsGenerating,
      refreshSidebar: s.refreshSidebar,
    })),
  );

  // 监听用户滚动位置
  useEffect(() => {
    const el = scrollContainerRef.current;
    if (!el) return;
    const onScroll = () => {
      isNearBottom.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => el.removeEventListener("scroll", onScroll);
  }, []);

  // 自动滚动 — 用户处于底部时才滚，不抢夺阅读中的用户
  useEffect(() => {
    if (isNearBottom.current) {
      const el = scrollContainerRef.current;
      if (el) el.scrollTop = el.scrollHeight;
    }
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

      elements.push(
        <TaskTree
          key={`tools-${currentTools[0].id}`}
          tools={allTools}
          isHistorical={isHistorical}
        />
      );

      currentTools = [];
    };

    // 只算一次，不在 forEach 里重复执行 O(n) 查找
    const lastUserIndex = messages.map(m => m.role).lastIndexOf("user");

    messages.forEach((msg, index) => {
      const isCurrentTurn = isGenerating && index >= lastUserIndex;
      const isLastMessage = index === messages.length - 1;

      if (msg.role === "thinking" || msg.role === "tool") {
        currentTools.push(msg);
      } else {
        // 生成中始终展开，生成结束才折叠
        const isTurnDone = !isCurrentTurn || !isGenerating;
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
                <>
                  <MarkdownBody text={msg.content} />
                  {msg.role === "assistant" && msg.fileChanges && (
                    <FileChangeSummary changes={msg.fileChanges} />
                  )}
                </>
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
       const isHistorical = !isGenerating;
       flushTools(isHistorical);
    } else if (isGenerating) {
       // 虽然没有 tools，但是处于生成状态，展示当前的 TaskTree 占位
       elements.push(
          <TaskTree
             key="current-tree-empty"
             tools={[]}
             isHistorical={false}
          />
       );
    }

    return elements;
  };

  const messageElements = renderMessages();

  return (
    <div ref={scrollContainerRef} className="flex-1 overflow-y-auto px-4 py-4">
      {messageElements}

      {/* 流式输出 — 光标紧跟在文字末尾 */}
      {isGenerating && streamBuffer && (
        <div className="mb-4 flex justify-start">
          <div className="max-w-[85%] px-2 py-1 text-sm w-full">
            <span className="whitespace-pre-wrap">{streamBuffer}</span>
            <span className="inline-block h-4 w-1.5 animate-pulse bg-[var(--color-accent)] align-middle ml-0.5" />
          </div>
        </div>
      )}

    </div>
  );
}
