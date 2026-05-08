/**
 * 对话操作 Hook。
 * 封装发送消息、取消生成和事件监听逻辑。
 * 思考内容作为 thinking 角色消息内联在消息流中。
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
import { toolLabel, toolDetail } from "../lib/toolLabels";
import type {
  ConversationSummary,
  Message,
  AgentState,
  ContextFile,
  ApprovalRequest,
} from "../types/chat";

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
    updateMessage,
    setActiveId,
    setLastUsage,
    setIsCompacting,
    addPendingApproval,
    setActiveContext,
  } = useChatStore();

  // 当前活跃的 thinking 消息 ID（用于流式更新）
  const thinkingMsgId = useRef<string | null>(null);
  const thinkingStart = useRef<number>(0);

  // 监听上下文压缩
  useTauriEvent("agent:compacting", () => {
    setIsCompacting(true);
  });
  useTauriEvent("agent:compacted", () => {
    setIsCompacting(false);
  });

  // 新增：监听 Agent 状态变更 — 新一轮思考时重置 intent 捕获
  useTauriEvent<{ state: AgentState }>("agent:state_changed", (event) => {
    setAgentState(event.state);
    if (event.state === "thinking") {
      intentCaptured.current = false;
      pendingIntent.current = null;
    }
  });

  // 新增：监听需要审批的工具
  useTauriEvent<ApprovalRequest>("agent:approval_needed", (event) => {
    addPendingApproval(event);
  });

  // 新增：监听上下文更新
  useTauriEvent<{ files: ContextFile[] }>("context:updated", (event) => {
    setActiveContext(event.files);
  });

  // 监听推理/思考内容（DeepSeek thinking mode）
  // 思考内容以 role="thinking" 消息内联在消息流中
  useTauriEvent<{ delta: string }>("agent:reasoning", (event) => {
    if (!thinkingMsgId.current) {
      thinkingStart.current = Date.now();
      const id = crypto.randomUUID();
      thinkingMsgId.current = id;
      appendMessage({
        id,
        role: "thinking",
        content: event.delta,
        timestamp: thinkingStart.current,
      });
    } else {
      updateMessage(thinkingMsgId.current, {
        content: (useChatStore.getState().messages.find(
          (m) => m.id === thinkingMsgId.current,
        )?.content || "") + event.delta,
      });
    }
  });

  // 监听流式 Token（首 token 时记录思考耗时，冻结 thinking 消息）
  useTauriEvent<AgentTokenEvent>("agent:token", (event) => {
    if (thinkingMsgId.current && thinkingStart.current > 0) {
      updateMessage(thinkingMsgId.current, {
        thinkingDurationMs: Date.now() - thinkingStart.current,
      });
      thinkingStart.current = 0;
    }
    appendToken(event.delta);
  });

  // 当前工具组的 intent（streamBuffer 中累积的上一轮过渡文本）
  const pendingIntent = useRef<string | null>(null);
  // 本轮是否已经捕获过 intent（一组工具只捕获一次）
  const intentCaptured = useRef(false);

  // 监听流式 Token（首 token 时记录思考耗时，冻结 thinking 消息）
  useTauriEvent<AgentTokenEvent>("agent:token", (event) => {
    if (thinkingMsgId.current && thinkingStart.current > 0) {
      updateMessage(thinkingMsgId.current, {
        thinkingDurationMs: Date.now() - thinkingStart.current,
      });
      thinkingStart.current = 0;
    }
    appendToken(event.delta);
  });

  // 监听工具调用 — 捕获 streamBuffer 中的过渡文本作为该组工具的 intent
  useTauriEvent<AgentToolCallEvent>("agent:tool_call", (event) => {
    setAgentState("executing_tool");

    // 每组工具的第一个 tool_call 捕获当前 streamBuffer 作为 intent
    if (!intentCaptured.current) {
      const buf = useChatStore.getState().streamBuffer.trim();
      if (buf) {
        pendingIntent.current = buf;
        setStreamBuffer(""); // 清空，让下一轮重新累积
      }
      intentCaptured.current = true;
    }

    appendMessage({
      id: `tool-${event.id}`,
      role: "tool",
      content: toolDetail(event.name, event.arguments),
      toolCallId: event.id,
      toolStatus: "running",
      timestamp: Date.now(),
      intent: pendingIntent.current ?? undefined,
    });
  });

  // 监听工具结果
  useTauriEvent<AgentToolResultEvent>("agent:tool_result", (event) => {
    const msgs = useChatStore.getState().messages;
    const match = msgs.find(
      (m) => m.role === "tool" && m.toolCallId === event.id,
    );
    if (match) {
      const status = event.isError ? "失败" : "完成";
      const detail = event.isError ? `\n${event.content.slice(0, 200)}` : "";
      updateMessage(match.id, {
        content: `${match.content} — ${status} (${event.durationMs}ms)${detail}`,
        toolStatus: event.isError ? "error" : "success",
      });
    }
    setAgentState("responding");
  });

  // 监听助手消息 — 清除 intent 状态（进入最终回复阶段）
  useTauriEvent<AgentMessageEvent>("agent:message", (event) => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
    intentCaptured.current = false;
    pendingIntent.current = null;
    appendMessage({
      id: crypto.randomUUID(),
      role: "assistant",
      content: event.content,
      timestamp: Date.now(),
    });
    setStreamBuffer("");
  });

  // 监听生成完成
  useTauriEvent<AgentDoneEvent>("agent:done", (event) => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
    intentCaptured.current = false;
    pendingIntent.current = null;
    setLastUsage({
      usage: event.usage,
      contextTokens: event.contextTokens,
      contextWindow: event.contextWindow,
      breakdown: event.breakdown,
    });
    setIsGenerating(false);
    setAgentState("done");
  });

  // 监听错误 — 追加为内联消息而非仅改状态
  useTauriEvent<AgentErrorEvent>("agent:error", (event) => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
    setIsGenerating(false);
    setAgentState("error");
    appendMessage({
      id: crypto.randomUUID(),
      role: "assistant",
      content: `❌ ${event.message}`,
      timestamp: Date.now(),
    });
    console.error("Agent 错误：", event.message);
  });

  // 发送消息
  const sendMessage = useCallback(
    async (content: string) => {
      const { activeId } = useChatStore.getState();
      thinkingMsgId.current = null;
      thinkingStart.current = 0;
      setIsGenerating(true);
      setAgentState("thinking");

      try {
        const { permissionMode } = useChatStore.getState();
        const { conversationId } = await apiSendMessage(
          activeId ?? undefined,
          content,
          permissionMode,
        );

        if (!activeId) setActiveId(conversationId);

        appendMessage({
          id: crypto.randomUUID(),
          role: "user",
          content,
          timestamp: Date.now(),
        });
      } catch (err) {
        setIsGenerating(false);
        setAgentState("error");
        appendMessage({
          id: crypto.randomUUID(),
          role: "assistant",
          content: `❌ 发送失败：${err}`,
          timestamp: Date.now(),
        });
        console.error("发送消息失败：", err);
      }
    },
    [setIsGenerating, setAgentState, setActiveId, appendMessage],
  );

  // 取消生成
  const cancel = useCallback(async () => {
    try {
      thinkingMsgId.current = null;
      thinkingStart.current = 0;
      await cancelGeneration();
      setIsGenerating(false);
      setAgentState("idle");
      setStreamBuffer("");
    } catch (err) {
      console.error("取消失败：", err);
    }
  }, [setIsGenerating, setAgentState, setStreamBuffer]);

  return { messages, sendMessage, cancel, isGenerating, agentState };
}

