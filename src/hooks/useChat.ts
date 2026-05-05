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
  AgentToolCallEvent,
  AgentToolResultEvent,
  AgentMessageEvent,
  AgentDoneEvent,
  AgentErrorEvent,
} from "../types/events";

export function useChat() {
  const {
    messages,
    isGenerating,
    agentState,
    setMessages,
    setIsGenerating,
    setAgentState,
    setStreamBuffer,
    appendToken,
    appendMessage,
    setActiveId,
  } = useChatStore();

  // 监听流式 Token
  useTauriEvent<AgentTokenEvent>("agent:token", useCallback((event) => {
    appendToken(event.delta);
  }, [appendToken]));

  // 监听工具调用
  useTauriEvent<AgentToolCallEvent>("agent:tool_call", useCallback((_event) => {
    // TODO: 实现工具调用卡片追加
  }, []));

  // 监听工具结果
  useTauriEvent<AgentToolResultEvent>("agent:tool_result", useCallback((_event) => {
    // TODO: 实现工具结果更新
  }, []));

  // 监听助手消息
  useTauriEvent<AgentMessageEvent>("agent:message", useCallback((event) => {
    const msg = {
      id: crypto.randomUUID(),
      role: "assistant" as const,
      content: event.content,
      timestamp: Date.now(),
    };
    appendMessage(msg);
    setStreamBuffer("");
  }, [appendMessage, setStreamBuffer]));

  // 监听生成完成
  useTauriEvent<AgentDoneEvent>("agent:done", useCallback(() => {
    setIsGenerating(false);
    setAgentState("done");
  }, [setIsGenerating, setAgentState]));

  // 监听错误
  useTauriEvent<AgentErrorEvent>("agent:error", useCallback((event) => {
    setIsGenerating(false);
    setAgentState("error");
    console.error("Agent 错误：", event.message);
  }, [setIsGenerating, setAgentState]));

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

        // 追加用户消息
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
    } catch (err) {
      console.error("取消失败：", err);
    }
  }, [setIsGenerating, setAgentState]);

  return {
    messages,
    sendMessage,
    cancel,
    isGenerating,
    agentState,
  };
}
