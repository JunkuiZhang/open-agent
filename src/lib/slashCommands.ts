/**
 * Slash 命令注册表。
 * 在输入框输入 "/" 可触发命令提示。
 */

import {
  setWorkspace,
  getWorkspace,
  openFolderDialog,
} from "./api";

/** Slash 命令定义 */
export interface SlashCommand {
  /** 命令名称（不含 / 前缀） */
  name: string;
  /** 简短描述 */
  description: string;
  /** 执行命令 */
  execute: () => Promise<string | null>;
}

/** 命令执行结果：成功返回提示文本，失败返回 null。convId 是当前活跃对话 ID */
type CommandHandler = (convId?: string) => Promise<string | null>;

/** 命令注册表 */
const commands = new Map<string, CommandHandler>();

/** 注册命令 */
export function registerCommand(name: string, handler: CommandHandler) {
  commands.set(name, handler);
}

/** 获取所有已注册命令的名称列表 */
export function getCommandNames(): string[] {
  return Array.from(commands.keys());
}

/** 获取命令的 handler */
export function getCommand(name: string): CommandHandler | undefined {
  return commands.get(name);
}

// ── 注册内置命令 ──

/** /open-project：选择项目文件夹打开 */
registerCommand("open-project", async (convId?: string): Promise<string | null> => {
  const folder = await openFolderDialog();
  if (folder) {
    await setWorkspace(folder, convId);
    return `已打开项目：${folder}`;
  }
  return null;
});

/** /workspace：显示当前工作空间 */
registerCommand("workspace", async (convId?: string): Promise<string | null> => {
  const path = await getWorkspace(convId);
  if (path) {
    return `当前工作空间：${path}`;
  }
  return "尚未打开工作空间。使用 /open-project 选择一个项目文件夹。";
});

/** /help：显示可用命令 */
registerCommand("help", async (): Promise<string | null> => {
  const cmds = getCommandNames();
  return `可用命令：\n${cmds.map((c) => `  /${c}`).join("\n")}`;
});
