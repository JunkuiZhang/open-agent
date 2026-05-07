//! 项目结构扫描器。
//!
//! 扫描项目目录：文件树（深度限制）、文件类型检测、
//! README/CLAUDE.md 发现、构建配置检测。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::tools::walk_dir;

/// 项目扫描结果
#[derive(Debug, Clone)]
pub struct ProjectInfo {
    /// 项目根目录
    pub root: PathBuf,
    /// 项目类型
    pub project_type: ProjectType,
    /// 构建配置文件列表
    pub build_files: Vec<PathBuf>,
    /// 文档文件列表
    pub doc_files: Vec<PathBuf>,
    /// 目录结构（按类型统计）
    pub dir_stats: DirStats,
    /// 文件树文本
    pub file_tree: String,
}

/// 项目类型
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectType {
    Rust,
    JavaScript,
    TypeScript,
    Python,
    Go,
    Mixed,
    Unknown,
}

impl ProjectType {
    pub fn as_str(&self) -> &str {
        match self {
            ProjectType::Rust => "Rust",
            ProjectType::JavaScript => "JavaScript",
            ProjectType::TypeScript => "TypeScript",
            ProjectType::Python => "Python",
            ProjectType::Go => "Go",
            ProjectType::Mixed => "混合项目",
            ProjectType::Unknown => "未知",
        }
    }
}

/// 目录统计
#[derive(Debug, Clone, Default)]
pub struct DirStats {
    /// 总文件数
    pub total_files: usize,
    /// 总目录数
    pub total_dirs: usize,
    /// 按扩展名的文件数量
    pub by_extension: HashMap<String, usize>,
}

/// 扫描项目目录，返回 ProjectInfo
pub fn scan_project(root: &Path) -> ProjectInfo {
    let mut build_files = Vec::new();
    let mut doc_files = Vec::new();
    let mut has_rust = false;
    let mut has_js = false;
    let mut has_py = false;
    let mut has_go = false;

    // 检测构建文件
    for entry in [
        "Cargo.toml",
        "package.json",
        "pyproject.toml",
        "go.mod",
        "Makefile",
        "CMakeLists.txt",
    ] {
        let path = root.join(entry);
        if path.exists() {
            build_files.push(path);
            match entry {
                "Cargo.toml" => has_rust = true,
                "package.json" => has_js = true,
                "pyproject.toml" => has_py = true,
                "go.mod" => has_go = true,
                _ => {}
            }
        }
    }

    // 检测文档文件
    for entry in ["README.md", "CLAUDE.md", "CONTRIBUTING.md", "CHANGELOG.md"] {
        let path = root.join(entry);
        if path.exists() {
            doc_files.push(path);
        }
    }

    // 判断项目类型
    let type_count = [has_rust, has_js, has_py, has_go]
        .iter()
        .filter(|&&x| x)
        .count();
    let project_type = match type_count {
        0 => ProjectType::Unknown,
        1 => {
            if has_rust {
                ProjectType::Rust
            } else if has_go {
                ProjectType::Go
            } else if has_py {
                ProjectType::Python
            } else {
                ProjectType::JavaScript
            }
        }
        _ => ProjectType::Mixed,
    };

    let mut dir_stats = DirStats::default();
    let mut tree = String::new();

    // 生成文件树（深度限制 3 层）
    walk_dir(root, Some(3), &mut |entry, depth| {
        let indent = "  ".repeat(depth);
        if entry.is_dir {
            tree.push_str(&format!("{indent}{}/\n", entry.name));
            dir_stats.total_dirs += 1;
        } else {
            tree.push_str(&format!("{indent}{}\n", entry.name));
            dir_stats.total_files += 1;
            if let Some(ext) = Path::new(entry.name).extension() {
                let ext = ext.to_string_lossy().to_string();
                *dir_stats.by_extension.entry(ext).or_insert(0) += 1;
            }
        }
        true
    });

    ProjectInfo {
        root: root.to_path_buf(),
        project_type,
        build_files,
        doc_files,
        dir_stats,
        file_tree: tree,
    }
}

// build_file_tree 已移除，改用共享 walk_dir
