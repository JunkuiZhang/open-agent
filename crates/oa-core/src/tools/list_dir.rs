//! 列出目录工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use serde_json::Value;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use super::walk_dir;
use crate::tools::validate_path;

pub struct ListDirTool {
    max_entries: usize,
}

impl ListDirTool {
    pub fn new() -> Self {
        Self { max_entries: 500 }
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
        let mut cnt = 0;
        let max = self.max_entries;

        // 先收集顶层条目并排序（目录优先），再用 walk_dir 递归
        let mut top_entries: Vec<_> = std::fs::read_dir(&path)
            .ok()
            .into_iter()
            .flat_map(|iter| iter.filter_map(|e| e.ok()))
            .collect();
        top_entries.sort_by(|a, b| {
            b.file_type()
                .map(|t| t.is_dir())
                .unwrap_or(false)
                .cmp(&a.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .then_with(|| a.file_name().cmp(&b.file_name()))
        });

        for entry in top_entries {
            if cnt >= max {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                out.push_str(&format!("  {name}/\n"));
                cnt += 1;
                if depth > 1 {
                    walk_dir(&entry.path(), Some(depth - 1), &mut |e, d| {
                        if cnt >= max {
                            return false;
                        }
                        let indent = "  ".repeat(d);
                        if e.is_dir {
                            out.push_str(&format!("{indent}  {}/\n", e.name));
                        } else {
                            let size = e.path.metadata().ok().map(|m| m.len()).unwrap_or(0);
                            out.push_str(&format!(
                                "{indent}  {}  ({})\n",
                                e.name,
                                format_size(size)
                            ));
                        }
                        cnt += 1;
                        true
                    });
                }
            } else {
                let size = entry.metadata().ok().map(|m| m.len()).unwrap_or(0);
                out.push_str(&format!("  {name}  ({})\n", format_size(size)));
                cnt += 1;
            }
        }

        if cnt >= max {
            out.push_str(&format!("\n--- 已达上限 {cnt} ---"));
        }
        ToolOutput::success(out)
    }
}

// list_entries 已移除，改用共享 walk_dir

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
