//! System Prompt 部分定义与缓存策略。
//!
//! 借鉴 cc-haha `systemPromptSections.ts` 的设计：
//! - 每个 section 有独立的缓存策略
//! - 全局缓存（进程级）用于不依赖会话的静态内容
//! - 会话缓存用于依赖会话信息的动态内容
//! - 非缓存（每次重新计算）用于高度易变的内容
//!
//! `SYSTEM_PROMPT_DYNAMIC_BOUNDARY` 标记静态与动态部分的边界，
//! 允许 API 提供商（如 Anthropic）对静态前缀进行 prompt caching。

use std::sync::Mutex;

/// 标记静态与动态部分的边界字符串。
/// 放置在最后一个全局可缓存 section 之后，第一个会话相关 section 之前。
pub const PROMPT_DYNAMIC_BOUNDARY: &str = "\n\n<!-- DYNAMIC_CONTENT_BOUNDARY -->\n";

/// Prompt 部分的缓存策略
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheStrategy {
    /// 进程级全局缓存 — 内容不依赖会话（如核心指令、安全规则），
    /// 仅在进程重启时重新计算
    GlobalCache,
    /// 会话级缓存 — 依赖会话信息（如项目结构、Git 状态），
    /// 在 /clear 或模型切换时失效
    SessionCache,
    /// 不缓存 — 每次 LLM 请求都重新计算（如日期、内存索引），
    /// 对于 DeepSeek 等具有 prompt caching 的 API，这些会破坏缓存键
    NoCache,
}

/// 一个可缓存的 prompt section
///
/// `compute` 闭包在缓存未命中时调用，结果按策略缓存。
pub struct PromptSection {
    /// 人类可读的名称（用于日志和调试）
    pub name: &'static str,
    /// 缓存策略
    pub cache_strategy: CacheStrategy,
    /// 同步计算函数
    compute: Box<dyn Fn() -> String + Send + Sync>,
    /// 缓存值（None = 未缓存或策略为 NoCache）
    cached_value: Mutex<Option<String>>,
}

impl PromptSection {
    /// 创建一个 prompt section
    pub fn new<F>(name: &'static str, cache_strategy: CacheStrategy, compute: F) -> Self
    where
        F: Fn() -> String + Send + Sync + 'static,
    {
        Self {
            name,
            cache_strategy,
            compute: Box::new(compute),
            cached_value: Mutex::new(None),
        }
    }

    /// 创建一个不缓存（每次重新计算）的 section
    pub fn uncached<F>(name: &'static str, compute: F) -> Self
    where
        F: Fn() -> String + Send + Sync + 'static,
    {
        Self::new(name, CacheStrategy::NoCache, compute)
    }

    /// 创建 session 缓存 section（/clear 时失效）
    pub fn session_cached<F>(name: &'static str, compute: F) -> Self
    where
        F: Fn() -> String + Send + Sync + 'static,
    {
        Self::new(name, CacheStrategy::SessionCache, compute)
    }

    /// 创建全局缓存 section（进程级不变）
    pub fn global_cached<F>(name: &'static str, compute: F) -> Self
    where
        F: Fn() -> String + Send + Sync + 'static,
    {
        Self::new(name, CacheStrategy::GlobalCache, compute)
    }

    /// 解析 section 内容（缓存命中则跳过计算）
    pub fn resolve(&self) -> String {
        match self.cache_strategy {
            CacheStrategy::NoCache => (self.compute)(),
            CacheStrategy::SessionCache | CacheStrategy::GlobalCache => {
                {
                    let cached = self.cached_value.lock().unwrap();
                    if let Some(ref val) = *cached {
                        return val.clone();
                    }
                }
                let result = (self.compute)();
                let mut cached = self.cached_value.lock().unwrap();
                *cached = Some(result.clone());
                result
            }
        }
    }

    /// 强制重新计算（下次 resolve 会重新计算）
    pub fn invalidate(&self) {
        let mut cached = self.cached_value.lock().unwrap();
        *cached = None;
    }

    /// 清除会话缓存（GlobalCache 保留）
    pub fn clear_session_cache(&self) {
        if self.cache_strategy == CacheStrategy::SessionCache {
            self.invalidate();
        }
    }
}

impl std::fmt::Debug for PromptSection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cached = self.cached_value.lock().unwrap();
        f.debug_struct("PromptSection")
            .field("name", &self.name)
            .field("cache_strategy", &self.cache_strategy)
            .field("cached", &cached.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_cache_hit() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering};
        let call_count = Arc::new(AtomicU32::new(0));
        let cc = call_count.clone();
        let section = PromptSection::new("test", CacheStrategy::SessionCache, move || {
            cc.fetch_add(1, Ordering::SeqCst);
            "cached_value".to_string()
        });

        let r1 = section.resolve();
        let r2 = section.resolve();
        assert_eq!(r1, "cached_value");
        assert_eq!(r2, "cached_value");
        assert_eq!(call_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_no_cache_recomputes() {
        let section = PromptSection::new("no_cache", CacheStrategy::NoCache, || {
            use std::sync::atomic::{AtomicU32, Ordering};
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            format!("value_{}", COUNTER.fetch_add(1, Ordering::SeqCst))
        });

        let r1 = section.resolve();
        let r2 = section.resolve();
        assert_ne!(r1, r2, "NoCache sections should recompute each time");
    }

    #[test]
    fn test_invalidate() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let section = PromptSection::new("inval_test", CacheStrategy::SessionCache, || {
            format!("value_{}", COUNTER.fetch_add(1, Ordering::SeqCst))
        });

        let r1 = section.resolve();
        let r2 = section.resolve();
        assert_eq!(r1, r2);

        section.invalidate();
        let r3 = section.resolve();
        assert_ne!(r3, r1, "after invalidate, should recompute");
    }

    #[test]
    fn test_clear_session_keeps_global() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static G_COUNTER: AtomicU32 = AtomicU32::new(0);
        static S_COUNTER: AtomicU32 = AtomicU32::new(0);

        let global = PromptSection::new("global", CacheStrategy::GlobalCache, || {
            format!("global_{}", G_COUNTER.fetch_add(1, Ordering::SeqCst))
        });
        let session = PromptSection::new("session", CacheStrategy::SessionCache, || {
            format!("session_{}", S_COUNTER.fetch_add(1, Ordering::SeqCst))
        });

        let g1 = global.resolve();
        let s1 = session.resolve();

        global.clear_session_cache();
        session.clear_session_cache();

        let g2 = global.resolve();
        let s2 = session.resolve();

        assert_eq!(g1, g2, "GlobalCache should survive clear_session_cache");
        assert_ne!(s1, s2, "SessionCache should be cleared");
    }
}
