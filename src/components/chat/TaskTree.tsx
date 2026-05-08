import { useState, useEffect } from "react";
import type { Message, AgentState } from "../../types/chat";

export default function TaskTree({
  tools,
  isHistorical,
  agentState,
  streamingText,
}: {
  tools: Message[];
  isHistorical: boolean;
  agentState: AgentState;
  /** 当前正在流式输出的过渡文本（仅活跃的 TaskTree 使用） */
  streamingText?: string;
}) {
  const [expanded, setExpanded] = useState(!isHistorical);

  useEffect(() => {
    setExpanded(!isHistorical);
  }, [isHistorical]);

  // If there are no tools and it's historical, don't show the workflow
  if (isHistorical && tools.length === 0) return null;

  return (
    <div className={`mx-4 transition-all ${
      isHistorical 
        ? 'mb-3 opacity-60 hover:opacity-100' 
        : 'mb-6 rounded-xl border border-[var(--color-border)] bg-[var(--color-bg-secondary)] p-4 shadow-sm'
    }`}>
      <div 
        className={`flex items-center justify-between ${isHistorical ? 'cursor-pointer select-none py-1' : 'mb-3'}`}
        onClick={() => isHistorical && setExpanded(!expanded)}
      >
        <div className="flex items-center gap-2">
          <span className="relative flex h-2 w-2">
            {!isHistorical && agentState !== "done" && agentState !== "error" && (
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-[var(--color-accent)] opacity-75"></span>
            )}
            <span className={`relative inline-flex rounded-full h-2 w-2 ${agentState === "error" ? "bg-red-500" : (isHistorical ? "bg-gray-400" : "bg-[var(--color-accent)]")}`}></span>
          </span>
          <h3 className={`font-semibold ${isHistorical ? 'text-[var(--color-text-secondary)] text-xs' : 'text-[var(--color-text)] text-sm'}`}>
            Agent 工作流 {isHistorical && `(${tools.length} 个操作)`}
          </h3>
        </div>
        {isHistorical && (
          <span className="text-[10px] text-[var(--color-text-secondary)]">
            {expanded ? "收起" : "展开"}
          </span>
        )}
      </div>
      
      {expanded && (
        <div className={`flex flex-col gap-2 border-l-2 border-black/10 dark:border-white/10 ml-1 pl-4 ${isHistorical ? 'mt-1' : 'mt-3'}`}>

          {/* State: Thinking */}
          <div className={`flex items-center gap-2 text-xs ${!isHistorical && agentState === "thinking" ? "text-[var(--color-accent)] font-medium" : "text-[var(--color-text-secondary)]"}`}>
            {!isHistorical && agentState === "thinking" ? (
               <span className="inline-block animate-spin">⟳</span>
            ) : (
               <span className="text-green-500">✓</span>
            )}
            <span>正在分析上下文并规划...</span>
          </div>

          {/* Tools Executed — 每个工具前如果有 intent 就渲染过渡文本 */}
          {tools.map((tool) => (
            <div key={tool.id} className="flex flex-col gap-1 text-xs">
              {/* 过渡文本：模型在调用该工具之前输出的意图文字 */}
              {tool.intent && (
                <div className="text-xs text-[var(--color-text)] font-medium leading-relaxed mt-1 mb-0.5">
                  {tool.intent}
                </div>
              )}
              <div className={`flex items-center gap-2 ${!isHistorical && tool.toolStatus === "running" ? "text-[var(--color-accent)] font-medium" : "text-[var(--color-text-secondary)]"}`}>
                {!isHistorical && tool.toolStatus === "running" ? (
                  <span className="inline-block animate-spin">⟳</span>
                ) : tool.toolStatus === "error" ? (
                  <span className="text-red-500">✗</span>
                ) : (
                  <span className="text-green-500">✓</span>
                )}
                <span><span className="font-mono">{tool.content}</span></span>
              </div>
              {tool.toolStatus === "error" && (
                <div className="ml-5 text-[10px] text-red-500 bg-red-500/10 px-2 py-1 rounded w-fit max-w-full truncate">
                  {tool.content}
                </div>
              )}
            </div>
          ))}

          {/* 实时流式过渡文本 — 模型正在输出下一批工具调用前的文字 */}
          {streamingText && (
            <div className="text-xs text-[var(--color-text)] font-medium leading-relaxed mt-1">
              {streamingText}
              <span className="inline-block h-3 w-1 animate-pulse bg-[var(--color-accent)] align-middle ml-0.5" />
            </div>
          )}

          {/* State: Responding */}
          {!streamingText && (isHistorical || agentState === "responding" || agentState === "done") && (
            <div className={`flex items-center gap-2 text-xs ${!isHistorical && agentState === "responding" ? "text-[var(--color-accent)] font-medium" : "text-[var(--color-text-secondary)]"}`}>
              {!isHistorical && agentState === "responding" ? (
                <span className="inline-block animate-spin">⟳</span>
              ) : (
                <span className="text-green-500">✓</span>
              )}
              <span>正在生成最终回复...</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
