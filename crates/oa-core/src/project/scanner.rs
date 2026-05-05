//! 项目结构扫描器。
//!
//! 扫描项目目录：文件树（深度限制）、文件类型检测、
//! README/CLAUDE.md 发现、构建配置检测。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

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
    build_file_tree(root, 0, 3, &mut tree, &mut dir_stats);

    ProjectInfo {
        root: root.to_path_buf(),
        project_type,
        build_files,
        doc_files,
        dir_stats,
        file_tree: tree,
    }
}

/// 递归构建文件树
fn build_file_tree(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    output: &mut String,
    stats: &mut DirStats,
) {
    if depth > max_depth {
        return;
    }

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    let indent = "  ".repeat(depth);
    let mut items: Vec<_> = entries.filter_map(|e| e.ok()).collect();

    // 排序：目录在前
    items.sort_by(|a, b| {
        let a_dir = a.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let b_dir = b.file_type().map(|t| t.is_dir()).unwrap_or(false);
        b_dir
            .cmp(&a_dir)
            .then_with(|| a.file_name().cmp(&b.file_name()))
    });

    for item in items {
        let name = item.file_name().to_string_lossy().to_string();

        // 跳过隐藏文件和常见忽略目录
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }

        if item.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            output.push_str(&format!("{indent}{name}/\n"));
            stats.total_dirs += 1;
            build_file_tree(&item.path(), depth + 1, max_depth, output, stats);
        } else {
            output.push_str(&format!("{indent}{name}\n"));
            stats.total_files += 1;

            if let Some(ext) = Path::new(&name).extension() {
                let ext = ext.to_string_lossy().to_string();
                *stats.by_extension.entry(ext).or_insert(0) += 1;
            }
        }
    }
}
