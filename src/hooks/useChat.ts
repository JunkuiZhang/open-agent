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
import type { Message } from "../types/chat";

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

  // 监听工具调用
  useTauriEvent<AgentToolCallEvent>("agent:tool_call", (event) => {
    setAgentState("executing_tool");
    appendMessage({
      id: `tool-${event.id}`,
      role: "tool",
      content: toolDetail(event.name, event.arguments),
      toolCallId: event.id,
      toolStatus: "running",
      timestamp: Date.now(),
    });
  });

  // 监听工具结果
  useTauriEvent<AgentToolResultEvent>("agent:tool_result", (event) => {
    const msgs = useChatStore.getState().messages;
    const match = [...msgs].reverse().find(
      (m) => m.role === "tool" && m.toolCallId,
    );
    if (match) {
      updateMessage(match.id, {
        content: `${match.content} — ${event.isError ? "失败" : "完成"} (${event.durationMs}ms)`,
        toolStatus: event.isError ? "error" : "success",
      });
    }
    setAgentState("responding");
  });

  // 监听助手消息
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

  // 监听生成完成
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

  // 监听错误（清理）
  useTauriEvent<AgentErrorEvent>("agent:error", (event) => {
    thinkingMsgId.current = null;
    thinkingStart.current = 0;
    setIsGenerating(false);
    setAgentState("error");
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
        const { conversationId } = await apiSendMessage(
          activeId ?? undefined,
          content,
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

/** 工具名称 → 中文标签 */
function toolLabel(name: string): string {
  const labels: Record<string, string> = {
    read_file: "读取文件",
    write_file: "写入文件",
    edit_file: "编辑文件",
    list_dir: "列出目录",
    bash: "执行命令",
    grep: "搜索代码",
    glob: "查找文件",
    get_project_context: "获取项目信息",
  };
  return labels[name] || `执行工具：${name}`;
}

/** 工具名称 + 关键参数 */
function toolDetail(name: string, args: Record<string, unknown>): string {
  const label = toolLabel(name);
  const detail = formatArgs(name, args);
  return detail ? `${label} — ${detail}` : label;
}

function formatArgs(name: string, args: Record<string, unknown>): string {
  const path = args.path as string | undefined;
  const cmd = args.command as string | undefined;
  const pattern = args.pattern as string | undefined;
  switch (name) {
    case "read_file":
    case "write_file":
    case "edit_file":
    case "list_dir":
      return path ? (path.split("/").pop() || path) : "";
    case "bash":
      return cmd ? (cmd.length > 60 ? cmd.slice(0, 60) + "..." : cmd) : "";
    case "grep":
    case "glob":
      return pattern || "";
    default:
      return "";
  }
}
