/**
 * 对话操作 Hook。
 * 封装发送消息、取消生成和事件监听逻辑。
 */
import { useCallback } from "react";
import { useChatStore } from "../stores/chatStore";
import { useTauriEvent } from "./useTauriEvent";
import { sendMessage as apiSendMessage, cancelGeneration } from "../lib/api";
import type {
  AgentTokenEvent,
  AgentMessageEvent,
  AgentDoneEvent,
  AgentErrorEvent,
} from "../types/events";

export function useChat() {
  const {
    messages,
    isGenerating,
    agentState,
    setIsGenerating,
    setAgentState,
    setStreamBuffer,
    appendToken,
    appendMessage,
    setActiveId,
  } = useChatStore();

  // 监听流式 Token
  useTauriEvent<AgentTokenEvent>("agent:token", (event) => {
    appendToken(event.delta);
  });

  // 监听助手消息
  useTauriEvent<AgentMessageEvent>("agent:message", (event) => {
    appendMessage({
      id: crypto.randomUUID(),
      role: "assistant",
      content: event.content,
      timestamp: Date.now(),
    });
    setStreamBuffer("");
  });

  // 监听生成完成
  useTauriEvent<AgentDoneEvent>("agent:done", () => {
    setIsGenerating(false);
    setAgentState("done");
  });

  // 监听错误（取消不算错误，恢复为 idle）
  useTauriEvent<AgentErrorEvent>("agent:error", (event) => {
    setIsGenerating(false);
    // 用户主动取消 → 恢复空闲；真正的错误 → 标记 error
    const isCancelled = event.message.includes("已被用户取消");
    setAgentState(isCancelled ? "idle" : "error");
    if (!isCancelled) {
      console.error("Agent 错误：", event.message);
    }
  });

  // 发送消息
  const sendMessage = useCallback(
    async (content: string) => {
      const { activeId } = useChatStore.getState();
      setIsGenerating(true);
      setAgentState("thinking");

      try {
        const { conversationId } = await apiSendMessage(
          activeId ?? undefined,
          content,
        );

        if (!activeId) {
          setActiveId(conversationId);
        }

        appendMessage({
          id: crypto.randomUUID(),
          role: "user",
          content,
          timestamp: Date.now(),
        });
      } catch (err) {
        setIsGenerating(false);
        setAgentState("error");
        console.error("发送消息失败：", err);
      }
    },
    [setIsGenerating, setAgentState, setActiveId, appendMessage],
  );

  // 取消生成
  const cancel = useCallback(async () => {
    try {
      await cancelGeneration();
      setIsGenerating(false);
      setAgentState("idle");
      setStreamBuffer("");
    } catch (err) {
      console.error("取消失败：", err);
    }
  }, [setIsGenerating, setAgentState, setStreamBuffer]);

  return {
    messages,
    sendMessage,
    cancel,
    isGenerating,
    agentState,
  };
}
