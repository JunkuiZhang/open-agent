//! 上下文注入负载构建器。
//!
//! 组合 Git 状态、项目结构和用户/系统指令，
//! 构建结构化的上下文注入文本，供 LLM 使用。

use std::path::Path;

use super::git::{GitInfo, get_git_info};
use super::scanner::{ProjectInfo, scan_project};

/// 项目上下文（合并扫描和 Git 信息）
#[derive(Debug, Clone)]
pub struct ProjectContext {
    /// 项目根目录
    pub root: String,
    /// 项目类型
    pub project_type: String,
    /// 文件统计
    pub file_summary: String,
    /// Git 信息（如果有）
    pub git_summary: Option<String>,
    /// 完整上下文文本（用于注入 LLM 系统提示词）
    pub context_text: String,
}

/// 构建项目上下文
pub fn build_context(project_root: &Path) -> ProjectContext {
    let project = scan_project(project_root);
    let git = get_git_info(project_root);

    let file_summary = build_file_summary(&project);
    let git_summary = git.as_ref().map(|g| build_git_summary(g));
    let context_text = build_context_text(&project, git.as_ref());

    ProjectContext {
        root: project.root.display().to_string(),
        project_type: project.project_type.as_str().to_string(),
        file_summary,
        git_summary,
        context_text,
    }
}

/// 构建文件统计摘要
fn build_file_summary(project: &ProjectInfo) -> String {
    let mut summary = String::new();
    summary.push_str(&format!(
        "项目类型：{}，共 {} 个文件，{} 个目录",
        project.project_type.as_str(),
        project.dir_stats.total_files,
        project.dir_stats.total_dirs
    ));

    if !project.build_files.is_empty() {
        let names: Vec<_> = project
            .build_files
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .collect();
        summary.push_str(&format!("\n构建配置：{}", names.join(", ")));
    }

    // 列出主要文件类型
    if !project.dir_stats.by_extension.is_empty() {
        let mut exts: Vec<_> = project.dir_stats.by_extension.iter().collect();
        exts.sort_by(|a, b| b.1.cmp(a.1));
        let top: Vec<_> = exts
            .iter()
            .take(5)
            .map(|(ext, count)| format!(".{ext} ({count})"))
            .collect();
        summary.push_str(&format!("\n主要文件类型：{}", top.join(", ")));
    }

    summary
}

/// 构建 Git 状态摘要
fn build_git_summary(git: &GitInfo) -> String {
    let mut summary = String::new();

    if let Some(ref branch) = git.current_branch {
        summary.push_str(&format!("当前分支：{branch}\n"));
    }

    let total_changes =
        git.staged_changes.len() + git.unstaged_changes.len() + git.untracked_files.len();

    if total_changes > 0 {
        summary.push_str(&format!("未提交变更：{total_changes} 个文件\n"));

        for change in &git.staged_changes {
            summary.push_str(&format!(
                "  [已暂存/{}] {}\n",
                change.status.as_str(),
                change.path
            ));
        }
        for change in &git.unstaged_changes {
            summary.push_str(&format!(
                "  [未暂存/{}] {}\n",
                change.status.as_str(),
                change.path
            ));
        }
        for file in &git.untracked_files {
            summary.push_str(&format!("  [未跟踪] {file}\n"));
        }
    } else {
        summary.push_str("工作区：干净\n");
    }

    if !git.recent_commits.is_empty() {
        summary.push_str("\n最近提交：\n");
        for commit in &git.recent_commits {
            summary.push_str(&format!(
                "  {} {} - {} ({})\n",
                commit.hash, commit.message, commit.author, commit.date
            ));
        }
    }

    summary
}

/// 构建完整的上下文注入文本
///
/// 此文本可添加到系统提示词中，让 LLM 感知项目环境。
fn build_context_text(project: &ProjectInfo, git: Option<&GitInfo>) -> String {
    let mut ctx = String::new();

    // 项目信息
    ctx.push_str("<project_context>\n");
    ctx.push_str(&format!("项目根目录：{}\n", project.root.display()));
    ctx.push_str(&format!("项目类型：{}\n", project.project_type.as_str()));
    ctx.push_str(&format!(
        "文件统计：{} 个文件，{} 个目录\n",
        project.dir_stats.total_files, project.dir_stats.total_dirs
    ));

    // Git 状态
    if let Some(git) = git {
        if let Some(ref branch) = git.current_branch {
            ctx.push_str(&format!("Git 分支：{branch}\n"));
        }

        if git.has_changes {
            ctx.push_str("Git 状态：有未提交的变更\n");
            if !git.staged_changes.is_empty() {
                ctx.push_str(&format!("  已暂存：{} 个文件\n", git.staged_changes.len()));
            }
            if !git.unstaged_changes.is_empty() {
                ctx.push_str(&format!(
                    "  未暂存：{} 个文件\n",
                    git.unstaged_changes.len()
                ));
            }
            if !git.untracked_files.is_empty() {
                ctx.push_str(&format!("  未跟踪：{} 个文件\n", git.untracked_files.len()));
            }
        }
    }

    // 项目结构
    ctx.push_str("\n项目文件结构：\n");
    ctx.push_str(&project.file_tree);

    ctx.push_str("</project_context>\n");

    ctx
}
