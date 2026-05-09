//! WebFetch 工具 — 抓取网页内容。
//!
//! 获取指定 URL 的 HTML 内容，提取文本（去除标签和脚本）。
//! 配合 WebSearch 使用：先搜索，再抓取具体页面。

use async_trait::async_trait;
use scraper::{Html, Selector};
use serde_json::Value;
use std::time::Duration;

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct WebFetchTool {
    max_chars: usize,
    timeout_secs: u64,
}

impl WebFetchTool {
    pub fn new() -> Self {
        Self {
            max_chars: 8000,
            timeout_secs: 15,
        }
    }
}

#[async_trait]
impl Tool for WebFetchTool {
    fn name(&self) -> &'static str {
        "web_fetch"
    }

    fn description(&self) -> &'static str {
        "抓取网页内容，提取文本。\
        \n\n何时使用:\
        \n- web_search 返回了相关结果，需要查看具体内容\
        \n- 直接打开已知的文档/API 页面获取细节\
        \n- 查看 GitHub README 或代码文件\
        \n\n限制: 返回纯文本（去除导航/广告等非内容元素），最多 8000 字符。\
        \n重要: 引用抓取内容时，必须在回复的 Sources 段落中以 Markdown 链接格式注明来源 URL。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "url": {
                    "type": "string",
                    "description": "要抓取的 URL。必须是完整的 https:// 链接"
                }
            },
            "required": ["url"]
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn call(&self, _ctx: ToolContext, args: Value) -> ToolOutput {
        let url = match args.get("url").and_then(|v| v.as_str()) {
            Some(u) => u,
            None => return ToolOutput::error("缺少必填参数：url"),
        };

        if !url.starts_with("https://") && !url.starts_with("http://") {
            return ToolOutput::error("URL 必须以 http:// 或 https:// 开头");
        }

        let client = match reqwest::Client::builder()
            .user_agent("open-agent/0.1 (web-fetch)")
            .timeout(Duration::from_secs(self.timeout_secs))
            .build()
        {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(format!("创建 HTTP 客户端失败：{e}")),
        };

        let response = match client.get(url).send().await {
            Ok(r) => r,
            Err(e) => return ToolOutput::error(format!("请求失败：{e}")),
        };

        if !response.status().is_success() {
            return ToolOutput::error(format!("HTTP {}", response.status()));
        }

        // 检查 Content-Type，只处理 HTML/文本
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();

        let body = match response.text().await {
            Ok(b) => b,
            Err(e) => return ToolOutput::error(format!("读取响应失败：{e}")),
        };

        let text = if content_type.contains("text/html") || content_type.is_empty() {
            extract_text(&body)
        } else if content_type.contains("text/") || content_type.contains("application/json") {
            body.clone()
        } else {
            return ToolOutput::error(format!("不支持的内容类型：{content_type}"));
        };

        let truncated: String = text.chars().take(self.max_chars).collect();
        let note = if text.len() > self.max_chars {
            format!(
                "\n\n... [内容在 {} 字符处截断，完整 {} 字符]",
                self.max_chars,
                text.len()
            )
        } else {
            String::new()
        };

        let result = format!("{truncated}{note}");
        ToolOutput::success(result)
    }
}

fn extract_text(html: &str) -> String {
    let mut document = Html::parse_document(html);

    // 用 CSS 选择器移除非内容元素（处理所有属性变体）
    let remove_selectors = [
        "script, style, nav, footer, header, aside",
        "[role=\"navigation\"]",
        "[role=\"banner\"]",
        "[role=\"contentinfo\"]",
        ".sidebar, .nav, .footer, .header, .menu",
    ];
    for sel_str in &remove_selectors {
        if let Ok(sel) = Selector::parse(sel_str) {
            let to_remove: Vec<_> = document.select(&sel).map(|e| e.id()).collect();
            for id in to_remove {
                if let Some(mut el) = document.tree.get_mut(id) {
                    el.detach();
                }
            }
        }
    }

    // 提取可见文本
    let text: String = document.root_element().text().collect::<Vec<_>>().join(" ");

    let re = regex::Regex::new(r"\s+").unwrap();
    re.replace_all(&text, " ").trim().to_string()
}
