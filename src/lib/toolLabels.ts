/** 工具名 → 中文标签（单一数据源） */
const LABELS: Record<string, string> = {
  read_file: "读取文件",
  write_file: "写入文件",
  edit_file: "编辑文件",
  list_dir: "列出目录",
  bash: "执行 Shell 命令",
  grep: "搜索代码",
  glob: "查找文件",
  manage_todo_list: "管理待办清单",
  get_project_context: "获取项目信息",
  agent: "子 Agent",
  web_search: "网页搜索",
  web_fetch: "抓取网页",
};

export function toolLabel(name: string): string {
  return LABELS[name] || `执行工具：${name}`;
}

/** 提取工具的关键参数用于展示 */
export function toolDetail(name: string, args: Record<string, unknown>): string {
  const label = toolLabel(name);
  const path = args.path as string | undefined;
  const cmd = args.command as string | undefined;
  const pattern = args.pattern as string | undefined;

  let detail = "";
  switch (name) {
    case "read_file":
    case "write_file":
    case "edit_file":
    case "list_dir":
      detail = path ? path : "";
      break;
    case "bash":
      detail = cmd ? (cmd.length > 60 ? cmd.slice(0, 60) + "..." : cmd) : "";
      break;
    case "grep":
    case "glob":
      detail = pattern || "";
      break;
  }

  return detail ? `${label} — ${detail}` : label;
}
