/**
 * Tauri IPC 调用封装。
 * 提供类型安全的 invoke() 包装函数。
 */

import { invoke } from "@tauri-apps/api/core";
import type {
  Message,
  ConversationSummary,
  Task,
} from "../types/chat";
import type { AppConfig } from "../types/config";
import type { ToolDefinition } from "../types/tool";

export type SendMessageResult =
  | { type: "conversation"; conversationId: string }
  | { type: "help"; content: string };

// ── 对话命令 ────────────────────────────────────────────────

/** 发送消息，返回对话 ID */
export async function sendMessage(
  conversationId: string | undefined,
  message: string,
  permissionMode?: string,
): Promise<SendMessageResult> {
  return invoke("send_message", { conversationId, message, permissionMode });
}

/** 取消当前生成 */
export async function cancelGeneration(): Promise<void> {
  return invoke("cancel_generation");
}

/** 获取对话历史 */
export async function getConversationHistory(
  conversationId: string,
): Promise<Message[]> {
  return invoke("get_conversation_history", { conversationId });
}

/** 列出所有对话 */
export async function listConversations(): Promise<ConversationSummary[]> {
  return invoke("list_conversations");
}

/** 删除对话 */
export async function deleteConversation(
  conversationId: string,
): Promise<void> {
  return invoke("delete_conversation", { conversationId });
}

/** 创建新对话 */
export async function newConversation(): Promise<{ conversationId: string }> {
  return invoke("new_conversation");
}

/** 重命名对话 */
export async function renameConversation(
  conversationId: string,
  title: string,
): Promise<void> {
  return invoke("rename_conversation", { conversationId, title });
}

/** 批准工具调用，可同时切换到 Auto 模式 */
export async function approveTool(switchToAuto?: boolean): Promise<void> {
  return invoke("approve_tool", { switchToAuto });
}

/** 拒绝工具调用 */
export async function denyTool(): Promise<void> {
  return invoke("deny_tool");
}



/** 获取当前 Agent 上下文中的文件列表 */
export async function getActiveContext(): Promise<
  { path: string; tokenEstimate: number; status: string }[]
> {
  return invoke("get_active_context");
}

/** 基于历史消息创建对话分支 */
export async function branchConversation(
  originalId: string,
  messageIndex: number,
): Promise<{ conversationId: string; title: string }> {
  return invoke("branch_conversation", { originalId, messageIndex });
}

// ── 配置命令 ────────────────────────────────────────────────

/** 获取配置 */
export async function getConfig(): Promise<AppConfig> {
  return invoke("get_config");
}

/** 更新配置 */
export async function updateConfig(config: AppConfig): Promise<void> {
  return invoke("update_config", { config });
}

// ── 项目命令 ────────────────────────────────────────────────

/** 获取项目上下文 */
export async function getProjectContext(
  path: string,
): Promise<Record<string, unknown>> {
  return invoke("get_project_context", { path });
}

/** 获取 Git 状态 */
export async function getGitStatus(
  path: string,
): Promise<Record<string, unknown>> {
  return invoke("get_git_status", { path });
}

// ── 工具命令 ────────────────────────────────────────────────

/** 列出可用工具 */
export async function listAvailableTools(): Promise<ToolDefinition[]> {
  return invoke("list_available_tools");
}

/** 列出所有可用 Skills */
export async function listSkills(): Promise<
  { name: string; description: string; allowedTools?: string[]; model?: string; sourcePath?: string }[]
> {
  return invoke("list_skills");
}

// ── 工作空间命令 ────────────────────────────────────────────

/** 设置工作空间路径 */
export type SetWorkspaceResult =
  | { requiresTrust: false; path: string }
  | { requiresTrust: true; path: string; risks: string[] };

export async function setWorkspace(
  path: string,
  conversationId?: string,
  trustProjectConfig?: boolean,
): Promise<SetWorkspaceResult> {
  return invoke("set_workspace", { path, conversationId, trustProjectConfig });
}

/** 获取指定对话的工作空间路径 */
export async function getWorkspace(
  conversationId?: string,
): Promise<string | null> {
  return invoke("get_workspace", { conversationId });
}

/** 打开文件夹选择对话框 */
export async function openFolderDialog(): Promise<string | null> {
  return invoke("open_folder_dialog");
}

// ── 系统命令 ────────────────────────────────────────────────

/** 回答模型提出的问题 */
export async function answerQuestion(answer: Record<string, unknown>): Promise<void> {
  return invoke("answer_question", { answer });
}

/** 读取任务列表 */
export async function getTasks(conversationId?: string): Promise<Task[]> {
  return invoke("get_tasks", { conversationId: conversationId ?? null });
}

/** 读取计划文件内容（Plan 模式右面板展示） */
export async function readPlanFile(): Promise<string | null> {
  return invoke("read_plan_file");
}

/** 提交计划审查反馈（批准/修改/拒绝） */
export async function reviewPlan(feedback: {
  action: "approve" | "modify" | "reject";
  comment?: string;
}): Promise<void> {
  return invoke("review_plan", { feedback });
}

/** 获取系统信息 */
export async function getSystemInfo(): Promise<{
  os: string;
  arch: string;
  version: string;
}> {
  return invoke("get_system_info");
}
