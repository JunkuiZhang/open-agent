//! Git 集成。
//!
//! 使用 gix crate 获取 Git 仓库信息：
//! 当前分支、变更文件、最近提交、仓库根目录。

use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::debug;

/// Git 仓库状态
#[derive(Debug, Clone)]
pub struct GitInfo {
    /// 仓库根目录
    pub repo_root: PathBuf,
    /// 当前分支名
    pub current_branch: Option<String>,
    /// 暂存区变更
    pub staged_changes: Vec<FileChange>,
    /// 工作区变更
    pub unstaged_changes: Vec<FileChange>,
    /// 未跟踪文件
    pub untracked_files: Vec<String>,
    /// 最近提交
    pub recent_commits: Vec<CommitInfo>,
    /// 是否有未提交的变更
    pub has_changes: bool,
}

/// 文件变更
#[derive(Debug, Clone)]
pub struct FileChange {
    /// 文件路径
    pub path: String,
    /// 变更类型
    pub status: ChangeStatus,
}

/// 变更状态
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
}

impl ChangeStatus {
    pub fn as_str(&self) -> &str {
        match self {
            ChangeStatus::Added => "新增",
            ChangeStatus::Modified => "修改",
            ChangeStatus::Deleted => "删除",
        }
    }
}

/// 提交信息
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub hash: String,
    pub message: String,
    pub author: String,
    pub date: String,
}

/// 获取 Git 仓库信息
/// 优先使用 gix，失败时回退到 git CLI
pub fn get_git_info(path: &Path) -> Option<GitInfo> {
    // 尝试用 gix 获取仓库信息
    let repo_root = match gix::discover(path) {
        Ok(repo) => repo
            .workdir()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| path.to_path_buf()),
        Err(_) => {
            // 回退到 git CLI
            match run_git(path, &["rev-parse", "--show-toplevel"]) {
                Ok(root) => PathBuf::from(root.trim()),
                Err(_) => {
                    debug!("未找到 Git 仓库：{}", path.display());
                    return None;
                }
            }
        }
    };

    let mut git_info = GitInfo {
        repo_root,
        current_branch: None,
        staged_changes: Vec::new(),
        unstaged_changes: Vec::new(),
        untracked_files: Vec::new(),
        recent_commits: Vec::new(),
        has_changes: false,
    };

    // 当前分支
    git_info.current_branch = current_branch_cli(path);

    // 状态扫描
    scan_status_cli(path, &mut git_info);

    // 最近提交
    git_info.recent_commits = recent_commits_cli(path, 5);

    git_info.has_changes = !git_info.staged_changes.is_empty()
        || !git_info.unstaged_changes.is_empty()
        || !git_info.untracked_files.is_empty();

    Some(git_info)
}

/// 通过 git CLI 获取当前分支
fn current_branch_cli(path: &Path) -> Option<String> {
    run_git(path, &["branch", "--show-current"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 通过 git CLI 扫描状态
fn scan_status_cli(path: &Path, git_info: &mut GitInfo) {
    // git status --porcelain
    let output = match run_git(path, &["status", "--porcelain"]) {
        Ok(o) => o,
        Err(_) => return,
    };

    for line in output.lines().take(200) {
        if line.len() < 3 {
            continue;
        }
        let status_code = &line[..2];
        let file_path = line[3..].trim().to_string();

        match status_code {
            "??" | "!!" => {
                git_info.untracked_files.push(file_path);
            }
            "A " | "AM" => {
                git_info.staged_changes.push(FileChange {
                    path: file_path,
                    status: ChangeStatus::Added,
                });
            }
            "M " | "MM" => {
                git_info.staged_changes.push(FileChange {
                    path: file_path,
                    status: ChangeStatus::Modified,
                });
            }
            "D " => {
                git_info.staged_changes.push(FileChange {
                    path: file_path,
                    status: ChangeStatus::Deleted,
                });
            }
            " M" | " D" | " A" => {
                let status = match &status_code[1..2] {
                    "M" | "A" => ChangeStatus::Modified,
                    "D" => ChangeStatus::Deleted,
                    _ => ChangeStatus::Modified,
                };
                git_info.unstaged_changes.push(FileChange {
                    path: file_path,
                    status,
                });
            }
            _ => {}
        }
    }
}

/// 通过 git CLI 获取最近提交
fn recent_commits_cli(path: &Path, count: usize) -> Vec<CommitInfo> {
    let fmt_str = "--format=format:%h|%s|%an|%ad";
    let count_str = format!("-{count}");
    let output = match run_git(path, &["log", &count_str, fmt_str, "--date=short"]) {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };

    output
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.splitn(4, '|').collect();
            if parts.len() < 4 {
                return None;
            }
            Some(CommitInfo {
                hash: parts[0].to_string(),
                message: parts[1].to_string(),
                author: parts[2].to_string(),
                date: parts[3].to_string(),
            })
        })
        .collect()
}

/// 执行 git 命令并返回 stdout
fn run_git(path: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(path)
        .output()
        .map_err(|e| format!("git 命令执行失败：{e}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}
