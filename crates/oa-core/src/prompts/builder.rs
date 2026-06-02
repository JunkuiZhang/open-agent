//! System Prompt 构建器。
//!
//! 借鉴 cc-haha `resolveSystemPromptSections()` 的设计：
//! 按顺序解析所有注册的 section，拼接时在静态/动态边界插入
//! `PROMPT_DYNAMIC_BOUNDARY` 标记。

use tracing::{debug, info};

use super::section::{CacheStrategy, PromptSection, PROMPT_DYNAMIC_BOUNDARY};

/// System Prompt 构建器
///
/// 管理一组 PromptSection，支持分层缓存。
/// GlobalCache sections 的缓存存储在 section 内部，跨构建器实例共享。
pub struct SystemPromptBuilder {
    sections: Vec<PromptSection>,
}

impl SystemPromptBuilder {
    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
        }
    }

    /// 添加一个 prompt section
    pub fn add(&mut self, section: PromptSection) -> &mut Self {
        self.sections.push(section);
        self
    }

    /// 构建 system prompt 字符串
    pub fn build(&mut self) -> String {
        let results: Vec<(&str, String)> = self
            .sections
            .iter()
            .map(|section| {
                let name = section.name;
                let content = section.resolve();
                debug!("Prompt section [{name}] resolved ({} chars)", content.len());
                (name, content)
            })
            .collect();

        let mut prompt = String::new();
        let mut last_strategy: Option<CacheStrategy> = None;
        let mut boundary_needed = false;

        for (i, (_name, content)) in results.iter().enumerate() {
            if content.is_empty() {
                continue;
            }

            let current_strategy = self.sections[i].cache_strategy;

            if let Some(prev) = last_strategy {
                if prev == CacheStrategy::GlobalCache
                    && current_strategy != CacheStrategy::GlobalCache
                    && !boundary_needed
                {
                    prompt.push_str(PROMPT_DYNAMIC_BOUNDARY);
                    boundary_needed = true;
                    info!("已插入 SYSTEM_PROMPT_DYNAMIC_BOUNDARY 标记");
                }
            }

            if prompt.is_empty() {
                prompt.push_str(content);
            } else if prompt.ends_with('\n') || content.starts_with('\n') {
                prompt.push_str(content);
            } else {
                prompt.push_str("\n\n");
                prompt.push_str(content);
            }

            last_strategy = Some(current_strategy);
        }

        prompt
    }

    /// 清除所有会话级缓存（GlobalCache 保留）
    pub fn clear_session_cache(&self) {
        for section in &self.sections {
            section.clear_session_cache();
        }
        info!("已清除所有 session-cached prompt sections");
    }
}

impl Default for SystemPromptBuilder {
    fn default() -> Self {
        Self::new()
    }
}
