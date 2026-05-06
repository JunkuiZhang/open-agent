//! 列出目录工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use crate::tools::validate_path;

pub struct ListDirTool {
    max_depth: usize,
    max_entries: usize,
}

impl ListDirTool {
    pub fn new() -> Self {
        Self {
            max_depth: 3,
            max_entries: 500,
        }
    }
}

#[async_trait]
impl Tool for ListDirTool {
    fn name(&self) -> &'static str {
        "list_dir"
    }
    fn description(&self) -> &'static str {
        "列出目录内容，返回文件类型、大小、树形结构。\
        \n\n何时使用: 了解项目结构、查看目录中有哪些文件、确认文件位置。不熟悉项目时先用 ListDir 获取概览。\
        \n\n何时不使用: 搜索特定文件用 Glob，搜索文件内容用 Grep。不要用 Bash ls/tree 替代。\
        \n\n参数: depth 控制递归深度（默认 1 只列当前目录）。目录优先排在文件前面。最大返回 500 条。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "目录的绝对路径" },
                "depth": { "type": "integer", "description": "递归深度，默认 1", "default": 1 }
            },
            "required": ["path"]
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }
    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let path_str = match args.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：path"),
        };
        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
        let path = match validate_path(path_str, &ctx.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };
        if !path.is_dir() {
            return ToolOutput::error(format!("不是目录：{path_str}"));
        }
        let mut out = format!("目录列表：{path_str}\n\n");
        match list_entries(&path, 1, depth, self.max_entries, &mut out, &mut 0) {
            Ok(c) => {
                if c >= self.max_entries {
                    out.push_str(&format!("\n--- 已达上限 {c} ---"));
                }
                ToolOutput::success(out)
            }
            Err(e) => ToolOutput::error(e),
        }
    }
}

fn list_entries(
    dir: &std::path::Path,
    cur: usize,
    max_d: usize,
    max_n: usize,
    out: &mut String,
    cnt: &mut usize,
) -> Result<usize, String> {
    if cur > max_d {
        return Ok(*cnt);
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            out.push_str(&format!("[无法读取：{e}]\n"));
            return Ok(*cnt);
        }
    };
    let mut items: Vec<_> = entries.filter_map(|e| e.ok()).collect();
    items.sort_by(|a, b| {
        b.file_type()
            .map(|t| t.is_dir())
            .unwrap_or(false)
            .cmp(&a.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .then_with(|| a.file_name().cmp(&b.file_name()))
    });
    let indent = "  ".repeat(cur);
    for entry in items {
        if *cnt >= max_n {
            break;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            out.push_str(&format!("{indent}  {name}/\n"));
            *cnt += 1;
            list_entries(&entry.path(), cur + 1, max_d, max_n, out, cnt)?;
        } else {
            let size = entry.metadata().ok().map(|m| m.len()).unwrap_or(0);
            out.push_str(&format!("{indent}  {name}  ({})\n", format_size(size)));
            *cnt += 1;
        }
    }
    Ok(*cnt)
}

fn format_size(bytes: u64) -> String {
    const U: &[&str] = &["B", "KB", "MB", "GB"];
    let mut s = bytes as f64;
    let mut u = 0;
    while s >= 1024.0 && u < U.len() - 1 {
        s /= 1024.0;
        u += 1;
    }
    format!("{s:.1} {}", U[u])
}
