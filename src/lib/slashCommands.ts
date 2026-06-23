/**
 * Slash 命令注册表。
 * 在输入框输入 "/" 可触发命令提示。
 *
 * 只有需要前端直接执行（如打开文件夹）的命令在这里注册。
 * 工作流类命令（如 commit、review）走 Rust 后端的 skill 系统。
 */

import {
  setWorkspace,
  getWorkspace,
  openFolderDialog,
  listSkills,
} from "./api";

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

// ── 内置前端命令（需要调 Tauri API，后端无法执行） ──

registerCommand("open-project", async (convId?: string): Promise<string | null> => {
  const folder = await openFolderDialog();
  if (folder) {
    const result = await setWorkspace(folder, convId);
    if (result.requiresTrust) {
      const message = [
        "此项目包含可执行的项目级配置：",
        "",
        ...result.risks.map((risk) => `- ${risk}`),
        "",
        "仅在信任此项目来源时继续打开。",
      ].join("\n");
      if (!window.confirm(message)) {
        return "已取消打开项目。";
      }
      await setWorkspace(folder, convId, true);
    }
    return `已打开项目：${folder}`;
  }
  return null;
});

registerCommand("workspace", async (convId?: string): Promise<string | null> => {
  const path = await getWorkspace(convId);
  if (path) {
    return `当前工作空间：${path}`;
  }
  return "尚未打开工作空间。使用 /open-project 选择一个项目文件夹。";
});

/** /help：合并前端命令和后端 skills，动态生成帮助文本 */
registerCommand("help", async (): Promise<string | null> => {
  const lines: string[] = [];

  // 前端命令
  const cmdNames = getCommandNames();
  if (cmdNames.length > 0) {
    lines.push("## 前端命令");
    for (const name of cmdNames) {
      lines.push(`- \`/${name}\``);
    }
  }

  // 后端 skills
  try {
    const skills = await listSkills();
    if (skills.length > 0) {
      if (lines.length > 0) lines.push("");
      lines.push("## 技能 (Skills)");
      for (const s of skills) {
        const desc = s.description ? ` — ${s.description}` : "";
        lines.push(`- \`/${s.name}\`${desc}`);
      }
      lines.push("\n输入 `/<name>` 来调用技能。");
    }
  } catch {
    // listSkills 失败不显示后端部分，不影响前端命令展示
  }

  if (lines.length === 0) {
    return "当前没有可用命令或技能。\n\n在 .open-agent/skills/ 目录下创建 .md 文件来定义技能。";
  }

  return lines.join("\n");
});
