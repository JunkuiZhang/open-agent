//! 记忆整合（Dream） — 类似 Claude Code AutoDream。
//!
//! 对话结束后检查时间门（距上次整合 ≥24h）和会话门（积累 ≥5 个新会话），
//! 满足条件时向当前对话注入整合提示词，让模型自动整理记忆。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};

/// 整合锁文件名
const LOCK_FILE: &str = ".consolidate-lock";

/// 时间门：距上次整合的最小间隔（小时）
const MIN_HOURS: i64 = 24;

/// 会话门：最少新会话数
const MIN_SESSIONS: usize = 5;

/// 读取上次整合时间（lock 文件的 mtime），返回 None 表示从未整合过
pub fn read_last_consolidated(mem_dir: &Path) -> Option<DateTime<Utc>> {
    let lock_path = mem_dir.join(LOCK_FILE);
    let modified = lock_path.metadata().ok()?.modified().ok()?;
    let dt: DateTime<Utc> = modified.into();
    Some(dt)
}

/// 更新整合锁（touch lock 文件，mtime = now）
pub fn touch_consolidation_lock(mem_dir: &Path) -> Result<(), String> {
    let lock_path = mem_dir.join(LOCK_FILE);
    if lock_path.exists() {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&lock_path)
            .map_err(|e| format!("打开整合锁失败：{e}"))?;
        file.set_modified(SystemTime::now())
            .map_err(|e| format!("更新整合锁失败：{e}"))?;
    } else {
        let _ = std::fs::create_dir_all(mem_dir);
        std::fs::write(&lock_path, "open-agent memory consolidation lock\n")
            .map_err(|e| format!("创建整合锁失败：{e}"))?;
    }
    Ok(())
}

/// 判断是否应该触发整合（检查时间门和会话门）
pub fn should_consolidate(
    mem_dir: &Path,
    session_count_since_last: usize,
) -> bool {
    let Some(last_at) = read_last_consolidated(mem_dir) else {
        // 从未整合过 → 直接进入会话门检查
        return session_count_since_last >= MIN_SESSIONS;
    };

    let hours_since = (Utc::now() - last_at).num_hours();
    hours_since >= MIN_HOURS && session_count_since_last >= MIN_SESSIONS
}

/// 统计自上次整合以来新增/活跃的会话数
pub fn count_sessions_since(
    store: &crate::conversation::store::ConversationStore,
    last_consolidated: Option<DateTime<Utc>>,
    current_conv_id: uuid::Uuid,
) -> usize {
    let threshold = last_consolidated.unwrap_or_else(|| {
        // 从未整合过 → 取 24 小时前
        Utc::now() - chrono::Duration::hours(MIN_HOURS)
    });

    store.count_updated_since(threshold, Some(current_conv_id))
}

/// 检查并触发整合。
///
/// 返回 `Some(path)` 表示需要整合，`path` 为记忆目录。
/// 调用方应通过 prompt 注入让模型知道需要整合。
pub fn check_and_trigger(
    mem_dir: &Path,
    store: &crate::conversation::store::ConversationStore,
    current_conv_id: uuid::Uuid,
) -> Option<PathBuf> {
    let last = read_last_consolidated(mem_dir);
    let count = count_sessions_since(store, last, current_conv_id);

    if should_consolidate(mem_dir, count) {
        tracing::info!(
            "Dream 触发：{} 个新会话，距上次整合 {:?}",
            count,
            last.map(|t| format!("{}h", (Utc::now() - t).num_hours()))
        );
        Some(mem_dir.to_path_buf())
    } else {
        None
    }
}
