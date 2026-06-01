//! Skills 系统核心模块。
//!
//! Skill 是纯文本工作流定义，由 YAML frontmatter + Markdown body 组成。
//! 用户可以创建 `.open-agent/skills/*.md` 文件来定义自定义工作流，
//! 通过 `/name` 显式调用或由 LLM 根据意图匹配隐式调用。

mod parser;

use std::path::Path;

pub use parser::parse_skill_file;

/// Skill 定义
#[derive(Debug, Clone)]
pub struct SkillDefinition {
    /// 唯一标识，kebab-case
    pub name: String,
    /// 一句话描述（LLM 根据这个匹配意图）
    pub description: String,
    /// 工具白名单（None = 全部可用）
    /// TODO: 引擎层在 skill 激活后根据此字段限制可用工具集
    pub allowed_tools: Option<Vec<String>>,
    /// 覆盖模型
    /// TODO: 引擎层在 skill 激活后切换到此模型
    pub model: Option<String>,
    /// 是否隐藏（不在列表中显示）
    pub hidden: bool,
    /// 文件来源路径（调试用）
    pub source_path: Option<std::path::PathBuf>,
    /// Markdown body（prompt 内容）
    pub body: String,
}

/// Skills 注册表 — 管理所有已加载的 skill
#[derive(Debug, Clone, Default)]
pub struct SkillRegistry {
    skills: Vec<SkillDefinition>,
}

impl SkillRegistry {
    /// 创建空的注册表
    pub fn new() -> Self {
        Self { skills: Vec::new() }
    }

    /// 从目录加载所有 .md 文件作为 skill
    /// 返回加载的数量
    pub fn load_from_dir(&mut self, dir: &Path) -> usize {
        let mut count = 0;
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.extension().map(|e| e != "md").unwrap_or(true) {
                continue;
            }
            let content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            match parse_skill_file(&content) {
                Ok(mut skill) => {
                    skill.source_path = Some(path);
                    // 同名 skill：后加载的覆盖先加载的（项目级优先于用户级）
                    self.skills.retain(|s| s.name != skill.name);
                    self.skills.push(skill);
                    count += 1;
                }
                Err(e) => {
                    tracing::warn!("解析 skill 文件失败 {}：{e}", path.display());
                }
            }
        }
        count
    }

    /// 加载内置 skills（编译时嵌入）
    ///
    /// 内置 skill 优先级最低，可被项目级/用户级同名 skill 覆盖。
    pub fn load_builtin(&mut self) -> usize {
        let skills = builtin_skills();
        let count = skills.len();
        for skill in skills {
            self.skills.retain(|s| s.name != skill.name);
            self.skills.push(skill);
        }
        count
    }

    /// 按名称查找
    pub fn find(&self, name: &str) -> Option<&SkillDefinition> {
        self.skills.iter().find(|s| s.name == name)
    }

    /// 获取所有非隐藏 skill 的数量
    pub fn count(&self) -> usize {
        self.visible_skills().count()
    }

    /// 迭代所有可见（非隐藏）的 skill
    pub fn visible_skills(&self) -> impl Iterator<Item = &SkillDefinition> {
        self.skills.iter().filter(|s| !s.hidden)
    }

    /// 生成注入到 system prompt 的 skill 列表文本
    /// 包含可见 skills 的 name + description
    pub fn list_for_prompt(&self) -> String {
        let lines: Vec<String> = self
            .visible_skills()
            .map(|s| format!("- `{}`: {}", s.name, s.description))
            .collect();
        if lines.is_empty() {
            return String::new();
        }
        lines.join("\n")
    }

    /// 获取所有可见 skills（用于 /help）
    pub fn all_visible(&self) -> Vec<&SkillDefinition> {
        self.visible_skills().collect()
    }
}

// ── 内置 Skills ──

fn builtin_skills() -> Vec<SkillDefinition> {
    vec![
        SkillDefinition {
            name: "commit".into(),
            description: "生成规范的 git commit message 并提交".into(),
            allowed_tools: Some(vec!["bash".into(), "read_file".into()]),
            model: None,
            hidden: false,
            source_path: None,
            body: include_str!("builtin/commit.md").into(),
        },
        SkillDefinition {
            name: "review".into(),
            description: "审查当前分支的改动，输出结构化审查报告".into(),
            allowed_tools: Some(vec![
                "bash".into(),
                "read_file".into(),
                "grep".into(),
                "glob".into(),
                "list_dir".into(),
            ]),
            model: None,
            hidden: false,
            source_path: None,
            body: include_str!("builtin/review.md").into(),
        },
    ]
}
