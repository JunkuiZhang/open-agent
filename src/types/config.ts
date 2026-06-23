/**
 * 配置相关类型定义。
 * 字段名使用 snake_case 以匹配 Rust 后端的 serde 序列化。
 */

export type PermissionMode = "auto" | "edit" | "plan";

/** LLM 配置（向后兼容） */
export interface LlmConfig {
  api_key: string;
  model: string;
  base_url: string;
  max_tokens: number;
  temperature: number;
}

/** 模型配置 */
export interface ModelProfile {
  id: string;
  name: string;
  api_key: string;
  base_url: string;
  model: string;
  max_tokens: number;
  temperature: number;
  context_window: number;
  reasoning_effort?: "high" | "max";
}

/** Agent 配置 */
export interface AgentProfile {
  id: string;
  name: string;
  model_id: string;
  system_prompt: string;
  max_tool_rounds: number;
  tool_timeout_ms: number;
  permission_mode: PermissionMode;
}

/** 上下文配置 */
export interface ContextConfig {
  window_size: number;
  compaction_strategy: "truncate_with_notice" | "drop_oldest";
  keep_recent_messages: number;
}

/** Agent 运行配置（向后兼容） */
export interface AgentConfig {
  system_prompt: string;
  max_tool_rounds: number;
  tool_timeout_ms: number;
  permission_mode: PermissionMode;
}

/** 功能开关 */
export interface FeatureFlags {
  mcp_support: boolean;
  multi_model: boolean;
  streaming: boolean;
  tool_visualization: boolean;
  workspace_aware: boolean;
}

/** 应用完整配置 */
export interface AppConfig {
  llm: LlmConfig;
  context: ContextConfig;
  agent: AgentConfig;
  features: FeatureFlags;
  models: ModelProfile[];
  agents: AgentProfile[];
}
