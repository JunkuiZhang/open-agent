//! 列出目录工具。
//!
//! 返回指定目录下的文件和子目录列表，
//! 包含文件类型、大小和修改时间。支持递归深度控制。

use async_trait::async_trait;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolOutput};
use crate::tools::validate_path;

/// 列出目录工具
pub struct ListDirTool {
    workspace_root: PathBuf,
    /// 最大递归深度
    max_depth: usize,
    /// 最大输出条目数
    max_entries: usize,
}

impl ListDirTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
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
        "列出指定目录的内容。返回文件类型、大小和修改时间。支持 depth 参数控制递归深度。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "目录的绝对路径"
                },
                "depth": {
                    "type": "integer",
                    "description": "递归深度，默认 1（仅当前目录）",
                    "default": 1
                }
            },
            "required": ["path"]
        })
    }

    async fn call(&self, args: Value) -> ToolOutput {
        let path_str = match args.get("path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolOutput::error("缺少必填参数：path"),
        };
        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(1) as usize;

        let path = match validate_path(path_str, &self.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        if !path.exists() {
            return ToolOutput::error(format!("目录不存在：{path_str}"));
        }
        if !path.is_dir() {
            return ToolOutput::error(format!("路径不是目录：{path_str}"));
        }

        // 收集目录条目
        let mut output = String::new();
        output.push_str(&format!("目录列表：{path_str}\n\n"));

        match list_entries(&path, 1, depth, self.max_entries, &mut output, &mut 0) {
            Ok(count) => {
                if count >= self.max_entries {
                    output.push_str(&format!(
                        "\n--- 已达到最大条目数限制 {count}，结果可能不完整 ---"
                    ));
                }
                ToolOutput::success(output)
            }
            Err(e) => ToolOutput::error(e),
        }
    }
}

/// 递归列出目录条目
fn list_entries(
    dir: &std::path::Path,
    current_depth: usize,
    max_depth: usize,
    max_entries: usize,
    output: &mut String,
    count: &mut usize,
) -> Result<usize, String> {
    if current_depth > max_depth {
        return Ok(*count);
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            output.push_str(&format!("  [无法读取：{e}]\n"));
            return Ok(*count);
        }
    };

    let mut entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
    // 排序：目录在前，文件在后，按名称字母序
    entries.sort_by(|a, b| {
        let a_is_dir = a.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let b_is_dir = b.file_type().map(|t| t.is_dir()).unwrap_or(false);
        b_is_dir
            .cmp(&a_is_dir)
            .then_with(|| a.file_name().cmp(&b.file_name()))
    });

    let indent = "  ".repeat(current_depth);

    for entry in entries {
        if *count >= max_entries {
            break;
        }

        let file_type = entry.file_type().ok();
        let metadata = entry.metadata().ok();
        let name = entry.file_name().to_string_lossy().to_string();

        let is_dir = file_type.as_ref().map(|t| t.is_dir()).unwrap_or(false);

        if is_dir {
            output.push_str(&format!("{indent}📁 {name}/\n"));
            *count += 1;
            // 递归进入子目录
            list_entries(
                &entry.path(),
                current_depth + 1,
                max_depth,
                max_entries,
                output,
                count,
            )?;
        } else {
            let size_str = metadata
                .as_ref()
                .map(|m| format_size(m.len()))
                .unwrap_or_else(|| "?".into());
            output.push_str(&format!("{indent}   {name}  ({size_str})\n"));
            *count += 1;
        }
    }

    Ok(*count)
}

/// 格式化文件大小
fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    format!("{:.1} {}", size, UNITS[unit])
}
