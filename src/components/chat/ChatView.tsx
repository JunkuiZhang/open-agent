/**
 * 对话视图 — 消息列表 + 输入区。
 */
import { useChat } from "../../hooks/useChat";
import MessageList from "./MessageList";
import ChatInput from "./ChatInput";

export default function ChatView() {
  const { messages, sendMessage, cancel, isGenerating, agentState } = useChat();

  return (
    <div className="flex h-full flex-col">
      <MessageList messages={messages} isGenerating={isGenerating} />
      <ChatInput
        onSend={sendMessage}
        onCancel={cancel}
        isGenerating={isGenerating}
        disabled={agentState === "error"}
      />
    </div>
  );
}
