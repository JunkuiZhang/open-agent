/**
 * 工具系统相关类型定义。
 */

/** 工具定义 */
export interface ToolDefinition {
  type: "function";
  function: {
    name: string;
    description: string;
    parameters: Record<string, unknown>;
  };
}

/** 工具执行结果 */
export interface ToolOutput {
  content: string;
  isError: boolean;
}
