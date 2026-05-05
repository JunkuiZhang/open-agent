/**
 * 配置相关类型定义。
 */

/** LLM 配置 */
export interface LlmConfig {
  model: string;
  baseUrl: string;
  maxTokens: number;
  temperature: number;
}

/** 上下文配置 */
export interface ContextConfig {
  windowSize: number;
  compactionStrategy: "summary" | "drop_oldest";
  keepRecentMessages: number;
}

/** Agent 配置 */
export interface AgentConfig {
  systemPrompt: string;
  maxToolRounds: number;
  toolTimeoutMs: number;
}

/** 功能开关 */
export interface FeatureFlags {
  mcpSupport: boolean;
  multiModel: boolean;
  streaming: boolean;
  toolVisualization: boolean;
  workspaceAware: boolean;
}

/** 应用完整配置 */
export interface AppConfig {
  llm: LlmConfig;
  context: ContextConfig;
  agent: AgentConfig;
  features: FeatureFlags;
}
