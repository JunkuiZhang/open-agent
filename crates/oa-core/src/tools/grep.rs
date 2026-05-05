//! 代码搜索工具。
//!
//! 基于正则表达式的文件内容搜索，支持 glob 文件过滤。
//! 返回匹配文件路径、行号和匹配行内容。

use async_trait::async_trait;
use regex::Regex;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolOutput};
use crate::tools::validate_path;

/// 代码搜索工具
pub struct GrepTool {
    workspace_root: PathBuf,
    /// 最大匹配数
    max_matches: usize,
}

impl GrepTool {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            max_matches: 100,
        }
    }
}

#[async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn description(&self) -> &'static str {
        "在项目文件中搜索匹配正则表达式的内容。支持 glob 模式过滤文件名。返回文件路径、行号和匹配行。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "搜索的正则表达式模式"
                },
                "path": {
                    "type": "string",
                    "description": "搜索目录的绝对路径，默认为项目根目录"
                },
                "glob": {
                    "type": "string",
                    "description": "文件名过滤 glob 模式，如 *.rs 或 src/**/*.rs"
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

        let search_path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| self.workspace_root.to_str().unwrap_or("."));
        let glob_filter = args.get("glob").and_then(|v| v.as_str());

        let regex = match Regex::new(pattern_str) {
            Ok(r) => r,
            Err(e) => return ToolOutput::error(format!("正则表达式无效：{e}")),
        };

        let search_path = match validate_path(search_path_str, &self.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };

        // 构建 glob 匹配器
        let glob_builder = match glob_filter {
            Some(pattern) => {
                let full_pattern = format!("{}/{}", search_path.display(), pattern);
                match glob::Pattern::new(&full_pattern) {
                    Ok(p) => Some(p),
                    Err(e) => return ToolOutput::error(format!("Glob 模式无效：{e}")),
                }
            }
            None => None,
        };

        let mut output = String::new();
        output.push_str(&format!(
            "搜索 \"{pattern_str}\" 在 {search_path_str}：\n\n"
        ));

        let mut matches_found = 0;
        let result = search_files(
            &search_path,
            &regex,
            glob_builder.as_ref(),
            &search_path,
            &self.workspace_root,
            &mut matches_found,
            self.max_matches,
            &mut output,
        );

        match result {
            Ok(_) => {
                if matches_found == 0 {
                    output.push_str("未找到匹配结果。");
                } else if matches_found >= self.max_matches {
                    output.push_str(&format!(
                        "\n--- 已达到最大匹配数限制 {matches_found}，结果可能不完整 ---"
                    ));
                }
                ToolOutput::success(output)
            }
            Err(e) => ToolOutput::error(e),
        }
    }
}

/// 递归搜索文件
fn search_files(
    dir: &std::path::Path,
    regex: &Regex,
    glob_pattern: Option<&glob::Pattern>,
    search_root: &std::path::Path,
    workspace_root: &std::path::Path,
    matches_found: &mut usize,
    max_matches: usize,
    output: &mut String,
) -> Result<(), String> {
    if *matches_found >= max_matches {
        return Ok(());
    }

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()), // 无法读取的目录跳过
    };

    for entry in entries.filter_map(|e| e.ok()) {
        if *matches_found >= max_matches {
            break;
        }

        let path = entry.path();
        let file_type = entry.file_type().ok();

        let is_dir = file_type.as_ref().map(|t| t.is_dir()).unwrap_or(false);

        if is_dir {
            // 跳过隐藏目录和 target/node_modules
            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name.starts_with('.') || dir_name == "target" || dir_name == "node_modules" {
                continue;
            }
            search_files(
                &path,
                regex,
                glob_pattern,
                search_root,
                workspace_root,
                matches_found,
                max_matches,
                output,
            )?;
        } else if file_type
            .as_ref()
            .map(|t| t.is_file() || t.is_symlink())
            .unwrap_or(true)
        {
            // glob 过滤
            if let Some(pattern) = glob_pattern {
                if !pattern.matches_path(&path) {
                    continue;
                }
            }

            // 跳过二进制文件（简易检测）
            if is_binary_file(&path) {
                continue;
            }

            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    for (line_num, line) in content.lines().enumerate() {
                        if *matches_found >= max_matches {
                            break;
                        }
                        if regex.is_match(line) {
                            let relative =
                                path.strip_prefix(workspace_root).unwrap_or(&path).display();
                            output.push_str(&format!(
                                "{}:{}  {}\n",
                                relative,
                                line_num + 1,
                                line.trim()
                            ));
                            *matches_found += 1;
                        }
                    }
                }
                Err(_) => continue, // 无法读取的文件跳过
            }
        }
    }

    Ok(())
}

/// 简易二进制文件检测（检查前 8KB 是否包含 null 字节）
fn is_binary_file(path: &std::path::Path) -> bool {
    if let Ok(data) = std::fs::read(path) {
        let check_len = data.len().min(8192);
        data[..check_len].contains(&0)
    } else {
        false
    }
}
