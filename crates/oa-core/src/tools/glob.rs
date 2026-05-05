//! Glob 文件模式匹配工具。
//!
//! 按 glob 模式查找文件，供 LLM 探索项目结构时使用。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolOutput};
use crate::tools::validate_path;

/// Glob 模式匹配工具
pub struct GlobTool {
    workspace_root: PathBuf,
    /// 最大返回条目数
    max_entries: usize,
}

impl GlobTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            max_entries: 200,
        }
    }
}

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &'static str {
        "glob"
    }

    fn description(&self) -> &'static str {
        "按 glob 模式查找文件，返回匹配的文件路径列表。用于探索项目结构和发现文件。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "Glob 模式，如 \"**/*.rs\" 或 \"src/**/*.tsx\""
                },
                "root": {
                    "type": "string",
                    "description": "搜索的根目录，默认为项目根目录"
                }
            },
            "required": ["pattern"]
        })
    }

    async fn call(&self, args: Value) -> ToolOutput {
        let pattern_str = match args.get("pattern").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：pattern"),
        };

        let root_str = args
            .get("root")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| self.workspace_root.to_str().unwrap_or("."));

        let root = match validate_path(root_str, &self.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        // 构建完整的 glob 模式
        let full_pattern = format!("{}/{}", root.display(), pattern_str);

        let pattern = match glob::Pattern::new(&full_pattern) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(format!("Glob 模式无效：{e}")),
        };

        let mut output = String::new();
        output.push_str(&format!(
            "Glob 搜索结果：\"{pattern_str}\" 在 {root_str}\n\n"
        ));

        let mut count = 0;
        let mut entries = Vec::new();

        // 遍历文件系统收集匹配项
        walk_for_glob(
            &root,
            &pattern,
            &self.workspace_root,
            &mut entries,
            &mut count,
            self.max_entries,
        );

        // 排序
        entries.sort();

        for entry in &entries {
            output.push_str(&format!("  {entry}\n"));
        }

        if count >= self.max_entries {
            output.push_str(&format!(
                "\n--- 已达到最大条目数限制 {count}，结果可能不完整 ---"
            ));
        } else {
            output.push_str(&format!("\n共 {count} 个匹配项"));
        }

        ToolOutput::success(output)
    }
}

/// 递归遍历目录，收集匹配 glob 模式的文件路径
fn walk_for_glob(
    dir: &std::path::Path,
    pattern: &glob::Pattern,
    workspace_root: &std::path::Path,
    entries: &mut Vec<String>,
    count: &mut usize,
    max_entries: usize,
) {
    if *count >= max_entries {
        return;
    }

    let dir_entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in dir_entries.filter_map(|e| e.ok()) {
        if *count >= max_entries {
            break;
        }

        let path = entry.path();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);

        // 跳过隐藏目录和常见忽略目录
        let name = entry.file_name().to_string_lossy().to_string();
        if is_dir {
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            walk_for_glob(&path, pattern, workspace_root, entries, count, max_entries);
        } else if pattern.matches_path(&path) {
            let relative = path.strip_prefix(workspace_root).unwrap_or(&path);
            entries.push(relative.display().to_string());
            *count += 1;
        }
    }
}
