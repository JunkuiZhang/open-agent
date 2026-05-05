/**
 * 对话操作 Hook。
 * 封装发送消息、取消生成和事件监听逻辑。
 * 使用 ref 跟踪已处理的消息以避免重复。
 */

import { useCallback, useRef } from "react";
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

/** 去重：跟踪最近处理过的消息内容 */
const seenContents = new Set<string>();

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

  // 用 ref 稳定回调引用，避免事件监听重复注册
  const appendTokenRef = useRef(appendToken);
  appendTokenRef.current = appendToken;
  const appendMessageRef = useRef(appendMessage);
  appendMessageRef.current = appendMessage;
  const setStreamBufferRef = useRef(setStreamBuffer);
  setStreamBufferRef.current = setStreamBuffer;
  const setIsGeneratingRef = useRef(setIsGenerating);
  setIsGeneratingRef.current = setIsGenerating;
  const setAgentStateRef = useRef(setAgentState);
  setAgentStateRef.current = setAgentState;
  const setActiveIdRef = useRef(setActiveId);
  setActiveIdRef.current = setActiveId;

  // 监听流式 Token
  useTauriEvent<AgentTokenEvent>(
    "agent:token",
    (event) => {
      appendTokenRef.current(event.delta);
    },
  );

  // 监听助手消息（带去重）
  useTauriEvent<AgentMessageEvent>(
    "agent:message",
    (event) => {
      const key = event.content.slice(0, 100);
      if (seenContents.has(key)) return;
      seenContents.add(key);

      const msg = {
        id: crypto.randomUUID(),
        role: "assistant" as const,
        content: event.content,
        timestamp: Date.now(),
      };
      appendMessageRef.current(msg);
      setStreamBufferRef.current("");

      // 定期清理旧的 key
      if (seenContents.size > 50) seenContents.clear();
    },
  );

  // 监听生成完成
  useTauriEvent<AgentDoneEvent>("agent:done", () => {
    setIsGeneratingRef.current(false);
    setAgentStateRef.current("done");
  });

  // 监听错误
  useTauriEvent<AgentErrorEvent>("agent:error", (event) => {
    setIsGeneratingRef.current(false);
    setAgentStateRef.current("error");
    console.error("Agent 错误：", event.message);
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
