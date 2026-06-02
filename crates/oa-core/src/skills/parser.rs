//! Skill 文件解析器。
//!
//! 解析 YAML frontmatter + Markdown body 格式的 skill 文件。
//! 文件格式：
//! ```markdown
//! ---
//! name: my-skill
//! description: 一句话描述
//! allowed-tools: bash, read_file
//! model: sonnet
//! hidden: false
//! ---
//! prompt body content...
//! ```

use super::SkillDefinition;

/// 解析 skill 文件内容，返回 SkillDefinition。
/// frontmatter 必须是合法的 YAML（key: value 格式）。
pub fn parse_skill_file(content: &str) -> Result<SkillDefinition, String> {
    let content = content.trim();

    // 检测 frontmatter 开始
    let rest = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
        .ok_or_else(|| "缺少 frontmatter 开头 ---".to_string())?;

    // 查找 frontmatter 结束
    let (frontmatter, body) = rest
        .split_once("\n---\n")
        .or_else(|| rest.split_once("\r\n---\r\n"))
        .or_else(|| rest.split_once("\n---\r\n"))
        .or_else(|| rest.split_once("\r\n---\n"))
        .or_else(|| {
            // 也处理末尾只有 "---" 没有后续内容的情况
            rest.strip_suffix("\n---")
                .or_else(|| rest.strip_suffix("\r\n---"))
                .map(|fm| (fm, ""))
        })
        .ok_or_else(|| "缺少 frontmatter 结尾 ---".to_string())?;

    let mut name = String::new();
    let mut description = String::new();
    let mut allowed_tools: Option<Vec<String>> = None;
    let mut model: Option<String> = None;
    let mut hidden = false;

    for line in frontmatter.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let colon = line
            .find(':')
            .ok_or_else(|| format!("无效的 frontmatter 行（缺少冒号）：{line}"))?;
        let key = &line[..colon];
        let value = line[colon + 1..].trim();
        match key.trim() {
            "name" => name = value.to_string(),
            "description" => description = value.to_string(),
            "allowed-tools" => {
                allowed_tools = Some(
                    value
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                );
            }
            "model" => model = Some(value.to_string()),
            "hidden" => hidden = value == "true",
            _ => {} // 忽略未知字段
        }
    }

    if name.is_empty() {
        return Err("缺少必填字段：name".into());
    }
    if description.is_empty() {
        return Err("缺少必填字段：description".into());
    }

    // name 必须是 kebab-case
    if name.contains(char::is_whitespace) || name.contains('/') {
        return Err(format!(
            "name 必须是 kebab-case 格式，不能包含空格或斜杠：{name}"
        ));
    }

    Ok(SkillDefinition {
        name,
        description,
        allowed_tools,
        model,
        hidden,
        source_path: None,
        body: body.trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic_skill() {
        let content = "\
---
name: code-review
description: 审查代码改动
---
请审查当前分支的所有改动。";
        let skill = parse_skill_file(content).unwrap();
        assert_eq!(skill.name, "code-review");
        assert_eq!(skill.description, "审查代码改动");
        assert_eq!(skill.body, "请审查当前分支的所有改动。");
        assert!(skill.allowed_tools.is_none());
        assert!(!skill.hidden);
    }

    #[test]
    fn test_parse_with_all_fields() {
        let content = "\
---
name: commit
description: 生成规范的 commit message
allowed-tools: bash, read_file
model: haiku
hidden: true
---
1. 运行 git diff --staged
2. 生成 conventional commits 格式的 message";
        let skill = parse_skill_file(content).unwrap();
        assert_eq!(skill.name, "commit");
        assert_eq!(skill.allowed_tools.unwrap(), vec!["bash", "read_file"]);
        assert_eq!(skill.model.unwrap(), "haiku");
        assert!(skill.hidden);
    }

    #[test]
    fn test_missing_name() {
        let content = "\
---
description: no name here
---
body";
        assert!(parse_skill_file(content).is_err());
    }

    #[test]
    fn test_missing_frontmatter() {
        assert!(parse_skill_file("just markdown, no frontmatter").is_err());
    }

    #[test]
    fn test_name_with_spaces_rejected() {
        let content = "\
---
name: my skill
description: test
---
body";
        assert!(parse_skill_file(content).is_err());
    }

    #[test]
    fn test_description_with_colon() {
        let content = "\
---
name: test
description: 使用 agent 工具，调用多个子 Agent 并行处理
---
body";
        let skill = parse_skill_file(content).unwrap();
        assert_eq!(
            skill.description,
            "使用 agent 工具，调用多个子 Agent 并行处理"
        );
    }
}
