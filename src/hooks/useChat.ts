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
    setIsGenerating,
    setAgentState,
    setStreamBuffer,
    appendToken,
    appendMessage,
    updateMessage,
    setActiveId,
  } = useChatStore();

  // 监听工具调用
  useTauriEvent<AgentToolCallEvent>("agent:tool_call", (event) => {
    setAgentState("executing_tool");
    const id = `tool-${event.id}`;
    appendMessage({
      id,
      role: "tool",
      content: `${toolLabel(event.name)}`,
      timestamp: Date.now(),
    });
  });

  // 监听工具结果
  useTauriEvent<AgentToolResultEvent>("agent:tool_result", (event) => {
    // 更新之前添加的工具消息
    const state = useChatStore.getState();
    const lastTool = [...state.messages].reverse().find(
      (m) => m.role === "tool" && m.content === toolLabel(event.name),
    );
    if (lastTool) {
      updateMessage(lastTool.id, {
        content: event.isError
          ? `${toolLabel(event.name)} — 失败 (${event.durationMs}ms)`
          : `${toolLabel(event.name)} — 完成 (${event.durationMs}ms)`,
        isError: event.isError,
      });
    }
  });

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

  // 监听错误
  useTauriEvent<AgentErrorEvent>("agent:error", (event) => {
    setIsGenerating(false);
    setAgentState("error");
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
