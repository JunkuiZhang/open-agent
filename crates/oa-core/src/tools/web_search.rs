//! WebSearch 工具 — 搜索网页。
//!
//! 通过 DuckDuckGo Lite 搜索，返回标题 + 摘要 + URL。
//! 无需 API Key，免费使用。

use async_trait::async_trait;
use scraper::{Html, Selector};
use serde_json::Value;
use tracing::warn;

use super::trait_def::{Tool, ToolContext, ToolOutput};

pub struct WebSearchTool {
    max_results: usize,
    timeout_secs: u64,
}

impl WebSearchTool {
    pub fn new() -> Self {
        Self {
            max_results: 8,
            timeout_secs: 10,
        }
    }
}

#[async_trait]
impl Tool for WebSearchTool {
    fn name(&self) -> &'static str {
        "web_search"
    }

    fn description(&self) -> &'static str {
        "搜索网页获取最新信息。\
        \n\n何时使用:\
        \n- 需要查找 API 文档、库的用法\
        \n- 需要了解最新技术方案或最佳实践\
        \n- 需要查找错误信息或调试方案\
        \n- 模型知识截止日期之后的信息\
        \n\n返回: 每条结果包含标题、摘要和 URL。最多返回 8 条。\
        \n\n提示: 搜索后通常需要用 web_fetch 抓取具体页面内容。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "搜索关键词。用空格分隔，尽量精确。例如 'Rust serde rename_all snake_case example'"
                }
            },
            "required": ["query"]
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn call(&self, _ctx: ToolContext, args: Value) -> ToolOutput {
        let query = match args.get("query").and_then(|v| v.as_str()) {
            Some(q) => q,
            None => return ToolOutput::error("缺少必填参数：query"),
        };

        let url = format!(
            "https://lite.duckduckgo.com/lite/?q={}",
            urlencoding(&query)
        );

        let client = reqwest::Client::builder()
            .user_agent("open-agent/0.1")
            .timeout(std::time::Duration::from_secs(self.timeout_secs))
            .build()
            .map_err(|e| format!("创建 HTTP 客户端失败：{e}"));

        let client = match client {
            Ok(c) => c,
            Err(e) => return ToolOutput::error(e),
        };

        let response = match client.get(&url).send().await {
            Ok(r) => r,
            Err(e) => return ToolOutput::error(format!("搜索请求失败：{e}")),
        };

        if !response.status().is_success() {
            return ToolOutput::error(format!("搜索返回 HTTP {}", response.status()));
        }

        let html = match response.text().await {
            Ok(t) => t,
            Err(e) => return ToolOutput::error(format!("读取响应失败：{e}")),
        };

        let results = parse_ddg_lite(&html, self.max_results);

        if results.is_empty() {
            return ToolOutput::success("未找到相关结果。");
        }

        let formatted: Vec<String> = results
            .iter()
            .enumerate()
            .map(|(i, r)| {
                format!(
                    "{}. {}\n   {}\n   {}",
                    i + 1,
                    r.title,
                    r.snippet,
                    r.url
                )
            })
            .collect();

        ToolOutput::success(formatted.join("\n\n"))
    }
}

struct SearchResult {
    title: String,
    snippet: String,
    url: String,
}

fn parse_ddg_lite(html: &str, max: usize) -> Vec<SearchResult> {
    let document = Html::parse_document(html);

    let row_sel = match Selector::parse("table + table tr") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let link_sel = match Selector::parse("a.result-link") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let snippet_sel = match Selector::parse("td.result-snippet") {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    let mut results = Vec::new();

    for row in document.select(&row_sel) {
        if results.len() >= max {
            break;
        }

        let title = row
            .select(&link_sel)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        let url = row
            .select(&link_sel)
            .next()
            .and_then(|el| el.value().attr("href"))
            .map(|href| {
                // DuckDuckGo lite 返回的是重定向 URL
                // 从 //duckduckgo.com/l/?uddg=... 提取实际 URL
                if let Some(uddg) = href.split("uddg=").nth(1) {
                    let raw = uddg.split('&').next().unwrap_or(uddg);
                    urldecode(raw)
                } else {
                    href.to_string()
                }
            })
            .unwrap_or_default();

        let snippet = row
            .select(&snippet_sel)
            .next()
            .map(|el| {
                el.text()
                    .collect::<String>()
                    .trim()
                    .chars()
                    .take(300)
                    .collect()
            })
            .unwrap_or_default();

        // 跳过无效行
        if title.is_empty() {
            continue;
        }

        results.push(SearchResult {
            title,
            snippet,
            url,
        });
    }

    // 回退：尝试更宽松的解析
    if results.is_empty() {
        warn!("DDG lite 主解析器无结果，尝试回退解析");
        return parse_ddg_fallback(html, max);
    }

    results
}

fn parse_ddg_fallback(html: &str, max: usize) -> Vec<SearchResult> {
    // 简单回退：查找所有链接和相邻文本
    use regex::Regex;

    let link_re = Regex::new(r#"<a[^>]*href="([^"]*)"[^>]*class="[^"]*result-link[^"]*"[^>]*>([^<]*)</a>"#).unwrap();
    let snippet_re = Regex::new(r#"<td class="result-snippet"[^>]*>(.*?)</td>"#).unwrap();

    let links: Vec<_> = link_re.captures_iter(html).take(max).collect();
    let snippets: Vec<_> = snippet_re.captures_iter(html).take(max).collect();

    let mut results = Vec::new();
    for (i, link_cap) in links.iter().enumerate() {
        let url = link_cap[1].to_string();
        let title = link_cap[2].trim().to_string();
        let snippet = snippets
            .get(i)
            .map(|c| {
                // 去除 HTML 标签
                let raw = &c[1];
                let re = Regex::new(r"<[^>]+>").unwrap();
                re.replace_all(raw, "").trim().chars().take(300).collect()
            })
            .unwrap_or_default();

        if title.is_empty() {
            continue;
        }

        results.push(SearchResult {
            title,
            snippet,
            url,
        });
    }

    results
}

/// 简单 URL 解码
fn urldecode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            } else {
                result.push('%');
                result.push_str(&hex);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    result
}

/// 简单 URL 编码
fn urlencoding(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            ' ' => "+".to_string(),
            c if c.is_ascii_alphanumeric() || "-_.~".contains(c) => c.to_string(),
            c => {
                let bytes = c.to_string().into_bytes();
                bytes
                    .iter()
                    .map(|b| format!("%{:02X}", b))
                    .collect::<Vec<_>>()
                    .join("")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_urlencoding() {
        let encoded = urlencoding("rust serde rename");
        assert_eq!(encoded, "rust+serde+rename");
    }
}
