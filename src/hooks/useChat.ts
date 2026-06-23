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
  ContextUpdatedEvent,
  SubAgentStartedEvent,
  SubAgentCompletedEvent,
  SubAgentEventPayload,
} from "../types/events";
import { toolDetail } from "../lib/toolLabels";
import type {
  AgentState,
  ApprovalRequest,
  SubAgentTool,
} from "../types/chat";

export function useChat() {
  const agentState = useChatStore((s) => s.agentState);
  const setIsGenerating = useChatStore((s) => s.setIsGenerating);
  const setAgentState = useChatStore((s) => s.setAgentState);
  const setStreamBuffer = useChatStore((s) => s.setStreamBuffer);
  const appendToken = useChatStore((s) => s.appendToken);
  const appendMessage = useChatStore((s) => s.appendMessage);
  const updateMessage = useChatStore((s) => s.updateMessage);
  const setActiveId = useChatStore((s) => s.setActiveId);
  const setLastUsage = useChatStore((s) => s.setLastUsage);
  const setIsCompacting = useChatStore((s) => s.setIsCompacting);
  const addPendingApproval = useChatStore((s) => s.addPendingApproval);
  const recordApproval = useChatStore((s) => s.recordApproval);
  const addActivity = useChatStore((s) => s.addActivity);
  const updateActivity = useChatStore((s) => s.updateActivity);
  const setContextFiles = useChatStore((s) => s.setContextFiles);
  const setLastTodoToolCall = useChatStore((s) => s.setLastTodoToolCall);

  // ── Refs ──
  const thinkingMsgId = useRef<string | null>(null);
  const thinkingStart = useRef<number>(0);
  const resetThinking = () => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
  };

  // ── 上下文压缩 ──
  useTauriEvent("agent:compacting", () => { setIsCompacting(true); });
  useTauriEvent("agent:compacted", () => { setIsCompacting(false); });

  // ── 状态变更 ──
  useTauriEvent<{ state: AgentState }>("agent:state_changed", (event) => {
    setAgentState(event.state);
  });

  // ── 审批 ──
  useTauriEvent<ApprovalRequest>("agent:approval_needed", (event) => {
    addPendingApproval(event);
    const target = approvalTarget(event);
    const entry = {
      id: `approval-${Date.now()}-${event.tool}`,
      type: "approval" as const,
      tool: event.tool,
      target,
      timestamp: Date.now(),
      status: "pending" as const,
      riskLevel: event.args.risk?.level,
    };
    recordApproval(entry);
    addActivity(entry);
  });

  useTauriEvent<ContextUpdatedEvent>("context:updated", (event) => {
    setContextFiles(event.files);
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

  // ── 工具调用 — 将当前 streamBuffer 固化为助手消息，然后追加工具消息 ──
  useTauriEvent<AgentToolCallEvent>("agent:tool_call", (event) => {
    setAgentState("executing_tool");

    // 把累积的流式文字固化为普通助手消息（就是本轮模型的过渡输出）
    const buf = useChatStore.getState().streamBuffer.trim();
    if (buf) {
      appendMessage({
        id: crypto.randomUUID(),
        role: "assistant",
        content: buf,
        timestamp: Date.now(),
      });
      setStreamBuffer("");
    }

    // 提取工具目标参数
    const args = event.arguments as Record<string, unknown>;
    const target = (args.path ?? args.command ?? args.pattern ?? "") as string;
    if (event.name === "manage_todo_list") {
      setLastTodoToolCall({ id: event.id, timestamp: Date.now() });
    }
    addActivity({
      id: event.id,
      type: "tool_call",
      tool: event.name,
      target: String(target),
      timestamp: Date.now(),
      status: "running",
    });

    appendMessage({
      id: `tool-${event.id}`,
      role: "tool",
      content: toolDetail(event.name, event.arguments),
      toolCallId: event.id,
      toolStatus: "running",
      timestamp: Date.now(),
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
    updateActivity(event.id, {
      type: "tool_result",
      status: event.isError ? "error" : "success",
      durationMs: event.durationMs,
      isError: event.isError,
    });
    setAgentState("responding");
  });

  // ── 子 Agent 启动 ──
  useTauriEvent<SubAgentStartedEvent>("agent:sub-agent-started", (event) => {
    appendMessage({
      id: `tool-${event.id}`,
      role: "tool",
      content: event.description,
      toolCallId: event.id,
      toolStatus: "running",
      timestamp: Date.now(),
      toolName: "agent",
      toolTarget: `${event.description} (${event.agentType})`,
    });
  });

  // ── 子 Agent 内部事件 ──
  useTauriEvent<SubAgentEventPayload>("agent:sub-agent-event", (event) => {
    const msgs = useChatStore.getState().messages;
    const agentMsg = msgs.find(
      (m) => m.role === "tool" && m.toolCallId === event.subAgentId,
    );
    if (!agentMsg) return;

    const prev = agentMsg.subAgentTools || [];

    if (event.kind === "tool_call") {
      const target = (event.arguments as Record<string, unknown> | undefined)?.path
        ?? (event.arguments as Record<string, unknown> | undefined)?.command
        ?? (event.arguments as Record<string, unknown> | undefined)?.pattern
        ?? "";
      const entry: SubAgentTool = {
        id: event.id,
        name: event.name,
        target: String(target),
        status: "running",
      };
      updateMessage(agentMsg.id, { subAgentTools: [...prev, entry] });
    } else {
      // tool_result
      const idx = prev.findIndex((t: SubAgentTool) => t.id === event.id);
      if (idx === -1) return;
      const updated = [...prev];
      updated[idx] = {
        ...updated[idx],
        status: event.isError ? "error" : "success",
        durationMs: event.durationMs,
      };
      updateMessage(agentMsg.id, { subAgentTools: updated });
    }
  });

  // ── 子 Agent 完成 ──
  useTauriEvent<SubAgentCompletedEvent>("agent:sub-agent-completed", (event) => {
    const msgs = useChatStore.getState().messages;
    const match = msgs.find(
      (m) => m.role === "tool" && m.toolCallId === event.id,
    );
    if (match) {
      const resultText = event.toolCalls > 0
        ? `子 Agent 完成，${event.toolCalls} 次工具调用`
        : "子 Agent 完成";
      updateMessage(match.id, {
        toolStatus: "success",
        toolDurationMs: event.elapsedMs,
        content: `${match.content}\n${resultText}`,
      });

      // 后台 Agent：通知已以 user 消息写入 store，触发自动续接
      if (event.output) {
        appendMessage({
          id: crypto.randomUUID(),
          role: "assistant",
          content: `[后台任务完成] ${resultText}`,
          timestamp: Date.now(),
        });
        // 自动触发新一轮 LLM 调用，让模型处理 task-notification
        const state = useChatStore.getState();
        if (state.activeId) {
          apiSendMessage(state.activeId, "", state.permissionMode).catch(console.error);
        }
      }
    }
    setAgentState("responding");
  });

  // ── 最终回复 ──
  useTauriEvent<AgentMessageEvent>("agent:message", (event) => {
    resetThinking();
    appendMessage({
      id: crypto.randomUUID(),
      role: "assistant",
      content: event.content,
      fileChanges: event.fileChanges,
      timestamp: Date.now(),
    });
    setStreamBuffer("");
  });

  // ── 生成完成 ──
  useTauriEvent<AgentDoneEvent>("agent:done", (event) => {
    resetThinking();
    setLastUsage({
      usage: event.usage,
      contextTokens: event.contextTokens,
      contextWindow: event.contextWindow,
      breakdown: event.breakdown,
      metrics: event.metrics,
    });
    setIsGenerating(false);
    setAgentState("done");
  });

  // ── 错误 ──
  useTauriEvent<AgentErrorEvent>("agent:error", (event) => {
    resetThinking();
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
      resetThinking();
      setIsGenerating(true);
      setAgentState("thinking");

      try {
        const { permissionMode } = useChatStore.getState();
        const result = await apiSendMessage(
          activeId ?? undefined,
          content,
          permissionMode,
        );

        appendMessage({
          id: crypto.randomUUID(),
          role: "user",
          content,
          timestamp: Date.now(),
        });

        if (result.type === "help") {
          appendMessage({
            id: crypto.randomUUID(),
            role: "assistant",
            content: result.content,
            timestamp: Date.now(),
          });
          setIsGenerating(false);
          setAgentState("done");
          return;
        }

        if (!activeId) setActiveId(result.conversationId);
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
      resetThinking();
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

function approvalTarget(event: ApprovalRequest): string {
  const args = event.args;
  return String(args.path ?? args.command ?? args.pattern ?? "");
}
