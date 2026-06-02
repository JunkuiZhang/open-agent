//! Memory 系统核心模块。
//!
//! 基于文件的记忆系统：一个记忆一个 .md 文件，
//! MEMORY.md 只存索引，模型按需 read_file 读取具体记忆。

use std::path::{Path, PathBuf};

// ── 类型 ──

/// 记忆类型
#[derive(Debug, Clone, PartialEq)]
pub enum MemoryType {
    /// 用户画像 — ~/.open-agent/memory/
    User,
    /// 行为反馈 — ~/.open-agent/memory/
    Feedback,
    /// 项目动态 — {workspace}/.open-agent/memory/
    Project,
    /// 外部引用 — {workspace}/.open-agent/memory/
    Reference,
}

impl MemoryType {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "user" => Some(Self::User),
            "feedback" => Some(Self::Feedback),
            "project" => Some(Self::Project),
            "reference" => Some(Self::Reference),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Feedback => "feedback",
            Self::Project => "project",
            Self::Reference => "reference",
        }
    }
}

/// 单条记忆
#[derive(Debug, Clone)]
pub struct MemoryEntry {
    /// 文件名 stem（kebab-case）
    pub name: String,
    /// 一句话摘要（出现在 MEMORY.md 索引中）
    pub description: String,
    /// 记忆类型
    pub memory_type: MemoryType,
    /// 文件路径
    pub path: PathBuf,
    /// Markdown body 内容
    pub body: String,
}

/// 索引条目（一行 = 一个记忆的快速引用）
pub struct IndexEntry {
    pub name: String,
    pub description: String,
    pub filename: String,
}

// ── 索引构建 ──

/// 生成 MEMORY.md 索引文本
///
/// 格式：每行 `- [标题](file.md) — 摘要`
pub fn build_memory_index(entries: &[MemoryEntry]) -> String {
    let lines: Vec<String> = entries
        .iter()
        .map(|e| {
            let filename = e
                .path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(&e.name);
            format!("- [{}]({filename}) — {}", e.description, e.name)
        })
        .collect();

    if lines.is_empty() {
        String::from("*暂无记忆条目*")
    } else {
        lines.join("\n")
    }
}

/// 截断索引文本（200行 / 25KB 限制）
pub fn truncate_index(index: &str) -> String {
    let lines: Vec<&str> = index.lines().collect();
    if lines.len() <= 200 && index.len() <= 25_000 {
        return index.to_string();
    }

    let mut truncated: String = lines.iter().take(200).copied()
        .collect::<Vec<_>>()
        .join("\n");

    if truncated.len() > 25_000 {
        let mut end = 25_000;
        while end > 0 && !truncated.is_char_boundary(end) {
            end -= 1;
        }
        if let Some(last_nl) = truncated[..end].rfind('\n') {
            truncated = truncated[..last_nl].to_string();
        } else {
            truncated = truncated[..end].to_string();
        }
    }

    truncated.push_str("\n\n*[索引超限（>200行或>25KB），部分条目已截断]*");
    truncated
}

// ── 加载 ──

/// 从目录加载所有记忆文件（skip MEMORY.md）
pub fn load_memories(dir: &Path) -> Vec<MemoryEntry> {
    let mut entries = Vec::new();
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return entries;
    };

    for entry in read_dir.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().map(|e| e != "md").unwrap_or(true) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if stem.eq_ignore_ascii_case("MEMORY") {
            continue;
        }

        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if let Some(entry) = parse_memory_file(&content, &path) {
            entries.push(entry);
        }
    }

    entries
}

// ── 解析 ──

/// 解析记忆文件（YAML frontmatter + Markdown body）
fn parse_memory_file(content: &str, path: &Path) -> Option<MemoryEntry> {
    let content = content.trim();
    let rest = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))?;

    let (frontmatter, body) = rest
        .split_once("\n---\n")
        .or_else(|| rest.split_once("\r\n---\r\n"))
        .or_else(|| rest.split_once("\n---\r\n"))
        .or_else(|| rest.split_once("\r\n---\n"))
        .or_else(|| rest.strip_suffix("\n---").map(|fm| (fm, "")))
        .or_else(|| rest.strip_suffix("\r\n---").map(|fm| (fm, "")))?;

    let mut name = String::new();
    let mut description = String::new();
    let mut memory_type = MemoryType::Feedback; // 默认

    for line in frontmatter.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let colon = line.find(':')?;
        let key = line[..colon].trim();
        let value = line[colon + 1..].trim();

        match key {
            "name" => name = value.to_string(),
            "description" => description = value.to_string(),
            "type" => {
                memory_type = MemoryType::from_str(value).unwrap_or(MemoryType::Feedback);
            }
            _ => {}
        }
    }

    if name.is_empty() || description.is_empty() {
        tracing::warn!("记忆文件 {} 缺少必填字段 name/description", path.display());
        return None;
    }

    // 从文件名 fallback name
    if name.is_empty() {
        name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
    }

    Some(MemoryEntry {
        name,
        description,
        memory_type,
        path: path.to_path_buf(),
        body: body.trim().to_string(),
    })
}

// ── 迁移 ──

/// 检查目录中的 MEMORY.md 是否为旧格式（包含实际内容而非索引）
pub fn is_legacy_memory_file(dir: &Path) -> bool {
    let path = dir.join("MEMORY.md");
    if !path.exists() {
        return false;
    }
    let Ok(content) = std::fs::read_to_string(&path) else {
        return false;
    };
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return false;
    }
    // 新格式：每行以 "- [" 开头
    // 旧格式：自由文本
    !trimmed.lines().all(|l| l.is_empty() || l.starts_with("- [") || l.starts_with('*'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_memory_file() {
        let content = "\
---
name: test-preference
description: 测试偏好
type: user
---
这是一条测试记忆。";
        let path = Path::new("/tmp/test-preference.md");
        let entry = parse_memory_file(content, path).unwrap();
        assert_eq!(entry.name, "test-preference");
        assert_eq!(entry.description, "测试偏好");
        assert_eq!(entry.memory_type, MemoryType::User);
        assert_eq!(entry.body, "这是一条测试记忆。");
    }

    #[test]
    fn test_build_memory_index() {
        let entries = vec![MemoryEntry {
            name: "test".into(),
            description: "测试摘要".into(),
            memory_type: MemoryType::User,
            path: PathBuf::from("/tmp/test.md"),
            body: "body".into(),
        }];
        let index = build_memory_index(&entries);
        assert!(index.contains("[测试摘要](test.md)"));
        assert!(index.contains("test"));
    }

    #[test]
    fn test_is_legacy_detection() {
        let dir = std::env::temp_dir();
        // 临时目录可能没有 MEMORY.md，旧格式检测返回 false
        assert!(!is_legacy_memory_file(&dir));
    }
}
