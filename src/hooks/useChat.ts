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
import { toolDetail } from "../lib/toolLabels";
import type {
  AgentState,
  ContextFile,
  ApprovalRequest,
} from "../types/chat";

export function useChat() {
  const {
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

  // ── Refs ──
  const thinkingMsgId = useRef<string | null>(null);
  const thinkingStart = useRef<number>(0);

  // ── 上下文压缩 ──
  useTauriEvent("agent:compacting", () => { setIsCompacting(true); });
  useTauriEvent("agent:compacted", () => { setIsCompacting(false); });

  /** 当前工具组的 intent（在 executing 阶段提前捕获，或由 tool_call 兜底捕获） */
  const pendingIntent = useRef<string | null>(null);
  /** 是否已为当前执行阶段捕获 intent */
  const intentCaptured = useRef(false);

  // ── 状态变更 ──
  useTauriEvent<{ state: AgentState }>("agent:state_changed", (event) => {
    setAgentState(event.state);
    if (event.state === "thinking") {
      intentCaptured.current = false;
      pendingIntent.current = null;
    }
    // 进入 executing 时提前捕获 intent（审批弹窗在 tool_call 之前，此时就需保存文本）
    if (event.state === "executing" && !intentCaptured.current) {
      const buf = useChatStore.getState().streamBuffer.trim();
      if (buf) {
        pendingIntent.current = buf;
        setStreamBuffer("");
      }
      intentCaptured.current = true;
    }
  });

  // ── 审批 ──
  useTauriEvent<ApprovalRequest>("agent:approval_needed", (event) => {
    addPendingApproval(event);
  });

  // ── 上下文文件更新 ──
  useTauriEvent<{ files: ContextFile[] }>("context:updated", (event) => {
    setActiveContext(event.files);
  });

  // ── reasoning（DeepSeek thinking mode）──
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

  // ── Token 流 ──
  useTauriEvent<AgentTokenEvent>("agent:token", (event) => {
    if (thinkingMsgId.current && thinkingStart.current > 0) {
      updateMessage(thinkingMsgId.current, {
        thinkingDurationMs: Date.now() - thinkingStart.current,
      });
      thinkingStart.current = 0;
    }
    appendToken(event.delta);
  });

  // ── 工具调用 — 使用预捕获的 pendingIntent 或从 streamBuffer 兜底捕获 ──
  useTauriEvent<AgentToolCallEvent>("agent:tool_call", (event) => {
    setAgentState("executing_tool");

    // 优先使用 executing 阶段预捕获的 intent，否则从 streamBuffer 兜底
    let intentText = pendingIntent.current;
    if (!intentText) {
      const buf = useChatStore.getState().streamBuffer.trim();
      if (buf) {
        intentText = buf;
        setStreamBuffer("");
      }
    }
    // 消费后清空，后续同一组的工具不带 intent
    pendingIntent.current = null;

    // 提取工具目标参数
    const args = event.arguments as Record<string, unknown>;
    const target = (args.path ?? args.command ?? args.pattern ?? "") as string;

    appendMessage({
      id: `tool-${event.id}`,
      role: "tool",
      content: toolDetail(event.name, event.arguments),
      toolCallId: event.id,
      toolStatus: "running",
      timestamp: Date.now(),
      intent: intentText || undefined,
      toolName: event.name,
      toolTarget: target,
    });
  });

  // ── 工具结果 ──
  useTauriEvent<AgentToolResultEvent>("agent:tool_result", (event) => {
    const msgs = useChatStore.getState().messages;
    const match = msgs.find(
      (m) => m.role === "tool" && m.toolCallId === event.id,
    );
    if (match) {
      updateMessage(match.id, {
        toolStatus: event.isError ? "error" : "success",
        toolDurationMs: event.durationMs,
        toolErrorContent: event.isError ? event.content.slice(0, 500) : undefined,
      });
    }
    setAgentState("responding");
  });

  // ── 最终回复 ──
  useTauriEvent<AgentMessageEvent>("agent:message", (event) => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
    appendMessage({
      id: crypto.randomUUID(),
      role: "assistant",
      content: event.content,
      timestamp: Date.now(),
    });
    setStreamBuffer("");
  });

  // ── 生成完成 ──
  useTauriEvent<AgentDoneEvent>("agent:done", (event) => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
    setLastUsage({
      usage: event.usage,
      contextTokens: event.contextTokens,
      contextWindow: event.contextWindow,
      breakdown: event.breakdown,
    });
    setIsGenerating(false);
    setAgentState("done");
  });

  // ── 错误 ──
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

  // ── 发送消息 ──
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

  // ── 取消生成 ──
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

  return { messages: useChatStore((s) => s.messages), sendMessage, cancel, isGenerating: useChatStore((s) => s.isGenerating), agentState };
}
