//! Glob 文件模式匹配工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use crate::tools::validate_path;

pub struct GlobTool {
    max_entries: usize,
}

impl GlobTool {
    pub fn new() -> Self {
        Self { max_entries: 200 }
    }
}

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &'static str {
        "glob"
    }
    fn description(&self) -> &'static str {
        "按 glob 模式查找文件，返回匹配的文件路径列表。\
        \n\n何时使用: 查找特定类型/命名模式的文件（如 \"**/*.rs\" 找所有 Rust 文件）。不熟悉目录结构时先用 Glob 定位文件，再用 Read 读取。\
        \n\n何时不使用: 搜索文件内容请用 Grep，不是 Glob。不要用 Bash find 或 ls 替代。\
        \n\n自动跳过: .git、target、node_modules 等目录。最大返回 200 条结果，超出截断。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Glob 模式，如 **/*.rs" },
                "root": { "type": "string", "description": "搜索根目录，默认项目根目录" }
            },
            "required": ["pattern"]
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }
    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let pattern_str = match args.get("pattern").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：pattern"),
        };
        let root_str = args
            .get("root")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| ctx.workspace_root.to_str().unwrap_or("."));
        let root = match validate_path(root_str, &ctx.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };
        let full = format!("{}/{}", root.display(), pattern_str);
        let pattern = match glob::Pattern::new(&full) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(format!("Glob 无效：{e}")),
        };
        let mut out = format!("Glob 结果：\"{pattern_str}\"\n\n");
        let mut entries = Vec::new();
        let mut cnt = 0;
        walk(
            &root,
            &pattern,
            &ctx.workspace_root,
            &mut entries,
            &mut cnt,
            self.max_entries,
        );
        entries.sort();
        for e in &entries {
            out.push_str(&format!("  {e}\n"));
        }
        if cnt >= self.max_entries {
            out.push_str(&format!("\n--- 已达上限 {cnt} ---"));
        } else {
            out.push_str(&format!("\n共 {cnt} 个匹配项"));
        }
        ToolOutput::success(out)
    }
}

fn walk(
    dir: &std::path::Path,
    pattern: &glob::Pattern,
    ws: &std::path::Path,
    entries: &mut Vec<String>,
    cnt: &mut usize,
    max: usize,
) {
    if *cnt >= max {
        return;
    }
    let list = match std::fs::read_dir(dir) {
        Ok(l) => l,
        Err(_) => return,
    };
    for entry in list.filter_map(|e| e.ok()) {
        if *cnt >= max {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            walk(&path, pattern, ws, entries, cnt, max);
        } else if pattern.matches_path(&path) {
            entries.push(path.strip_prefix(ws).unwrap_or(&path).display().to_string());
            *cnt += 1;
        }
    }
}
