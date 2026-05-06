//! 代码搜索工具。无状态——workspace 通过 ToolContext 注入。

use async_trait::async_trait;
use regex::Regex;
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolContext, ToolOutput};
use crate::tools::validate_path;

pub struct GrepTool {
    max_matches: usize,
}

impl GrepTool {
    pub fn new() -> Self {
        Self { max_matches: 100 }
    }
}

#[async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &'static str {
        "grep"
    }
    fn description(&self) -> &'static str {
        "在项目文件中搜索匹配正则表达式的内容。\
        \n\n何时使用: 查找函数定义、变量引用、导入语句、错误信息对应的源码位置。比 Bash grep 更快且自动跳过 node_modules/target。\
        \n\n参数: pattern 支持标准正则语法。glob 用于文件名过滤（如 \"*.rs\" 只搜 Rust 文件）。path 默认项目根目录。\
        \n\n注意事项: 如果匹配过多（100+），结果会截断。缩小搜索范围或用更精确的正则。不要用此工具读取文件——使用 Read。"
    }
    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "正则表达式模式" },
                "path": { "type": "string", "description": "搜索目录，默认项目根目录" },
                "glob": { "type": "string", "description": "文件名 glob 过滤，如 *.rs" }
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
        let search_path_str = args
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| ctx.workspace_root.to_str().unwrap_or("."));
        let glob_filter = args.get("glob").and_then(|v| v.as_str());
        let regex = match Regex::new(pattern_str) {
            Ok(r) => r,
            Err(e) => return ToolOutput::error(format!("正则无效：{e}")),
        };
        let search_path = match validate_path(search_path_str, &ctx.workspace_root) {
            Ok(p) => p,
            Err(e) => return ToolOutput::error(e),
        };
        let glob_pat = match glob_filter {
            Some(g) => match glob::Pattern::new(&format!("{}/{}", search_path.display(), g)) {
                Ok(p) => Some(p),
                Err(e) => return ToolOutput::error(format!("Glob 无效：{e}")),
            },
            None => None,
        };
        let mut out = format!("搜索 \"{pattern_str}\" 在 {search_path_str}：\n\n");
        let mut found = 0;
        let res = do_search(
            &search_path,
            &regex,
            glob_pat.as_ref(),
            &ctx.workspace_root,
            &mut found,
            self.max_matches,
            &mut out,
        );
        if found == 0 {
            out.push_str("未找到。");
        }
        if found >= self.max_matches {
            out.push_str(&format!("\n--- 已达上限 {found} ---"));
        }
        match res {
            Ok(_) => ToolOutput::success(out),
            Err(e) => ToolOutput::error(e),
        }
    }
}

fn do_search(
    dir: &std::path::Path,
    regex: &Regex,
    pattern: Option<&glob::Pattern>,
    workspace: &PathBuf,
    found: &mut usize,
    max: usize,
    out: &mut String,
) -> Result<(), String> {
    if *found >= max {
        return Ok(());
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    for entry in entries.filter_map(|e| e.ok()) {
        if *found >= max {
            break;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            do_search(&path, regex, pattern, workspace, found, max, out)?;
        } else if pattern.map_or(true, |p| p.matches_path(&path)) {
            if let Ok(data) = std::fs::read(&path) {
                if data.iter().take(8192).any(|&b| b == 0) {
                    continue;
                } // skip binary
            }
            if let Ok(content) = std::fs::read_to_string(&path) {
                for (ln, line) in content.lines().enumerate() {
                    if *found >= max {
                        break;
                    }
                    if regex.is_match(line) {
                        let rel = path.strip_prefix(workspace).unwrap_or(&path).display();
                        out.push_str(&format!("{rel}:{}  {}\n", ln + 1, line.trim()));
                        *found += 1;
                    }
                }
            }
        }
    }
    Ok(())
}
