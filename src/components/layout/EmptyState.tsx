/**
 * 欢迎页 — 无活跃对话时显示。
 */
import { useChatStore } from "../../stores/chatStore";
import { newConversation } from "../../lib/api";

export default function EmptyState() {
  const { setActiveId, setMessages, setAgentState, setIsGenerating } = useChatStore();

  const handleStart = async () => {
    try {
      const { conversationId } = await newConversation();
      setActiveId(conversationId);
      setMessages([]);
      setAgentState("idle");
      setIsGenerating(false);
    } catch (e) {
      console.error("创建对话失败：", e);
    }
  };

  return (
    <div className="flex h-full flex-col items-center justify-center text-[var(--color-text-secondary)]">
      <h1 className="mb-2 text-2xl font-bold text-[var(--color-text)]">Open Agent</h1>
      <p className="mb-6 text-sm">AI 编程助手，帮助编写、理解和调试代码</p>
      <button
        onClick={handleStart}
        className="rounded-lg bg-[var(--color-accent)] px-6 py-2.5 text-sm font-medium text-white hover:opacity-90 transition-opacity"
      >
        开始新对话
      </button>
    </div>
  );
}
