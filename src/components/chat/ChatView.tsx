/**
 * 对话视图 — 消息列表 + 输入区。
 */
import { useChat } from "../../hooks/useChat";
import { useChatStore } from "../../stores/chatStore";
import MessageList from "./MessageList";
import ChatInput from "./ChatInput";
import ApprovalDialog from "./ApprovalDialog";

export default function ChatView() {
  const { messages, sendMessage, cancel, isGenerating, agentState } = useChat();
  const isCompacting = useChatStore((s) => s.isCompacting);

  return (
    <div className="flex h-full flex-col">
      {isCompacting && (
        <div className="flex items-center gap-2 bg-yellow-50 px-4 py-2 text-xs text-yellow-800 dark:bg-yellow-900/20 dark:text-yellow-200 border-b border-yellow-200">
          <span className="inline-block h-2 w-2 animate-pulse rounded-full bg-yellow-500" />
          正在压缩上下文，生成对话摘要...
        </div>
      )}
      <MessageList messages={messages} isGenerating={isGenerating} />
      <ChatInput
        onSend={sendMessage}
        onCancel={cancel}
        isGenerating={isGenerating}
        disabled={agentState === "error"}
      />
      <ApprovalDialog />
    </div>
  );
}
