/**
 * 对话视图 — 消息列表 + 输入区。
 */
import { useState } from "react";
import { useChat } from "../../hooks/useChat";
import { useChatStore } from "../../stores/chatStore";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import MessageList from "./MessageList";
import ChatInput from "./ChatInput";
import ApprovalDialog from "./ApprovalDialog";
import QuestionDialog from "./QuestionDialog";

interface QuestionEvent {
  question: string;
  options: { label: string; description: string }[];
  multiSelect: boolean;
}

export default function ChatView() {
  const { messages, sendMessage, cancel, isGenerating, agentState } = useChat();
  const isCompacting = useChatStore((s) => s.isCompacting);
  const [pendingQuestion, setPendingQuestion] = useState<QuestionEvent | null>(null);

  useTauriEvent<QuestionEvent>("agent:question", (event) => {
    setPendingQuestion(event);
  });

  return (
    <div className="flex h-full flex-col relative bg-[var(--color-bg)]">
      {isCompacting && (
        <div className="flex items-center gap-2 bg-yellow-50 px-4 py-2 text-xs text-yellow-800 dark:bg-yellow-900/20 dark:text-yellow-200 border-b border-[var(--color-border)] shadow-sm z-10">
          <span className="inline-block h-2 w-2 animate-pulse rounded-full bg-yellow-500" />
          正在压缩上下文，生成对话摘要...
        </div>
      )}

      <MessageList messages={messages} isGenerating={isGenerating} />

      <div className="shrink-0 bg-[var(--color-bg)] z-10 shadow-[0_-10px_20px_rgba(0,0,0,0.02)] border-t border-[var(--color-border)]/50">
        <ChatInput
          onSend={sendMessage}
          onCancel={cancel}
          isGenerating={isGenerating}
          disabled={agentState === "error"}
        />
      </div>
      <ApprovalDialog />
      {pendingQuestion && (
        <QuestionDialog
          question={pendingQuestion}
          onDone={() => setPendingQuestion(null)}
        />
      )}
    </div>
  );
}
