//! DeepSeek-only model capability table.

/// DeepSeek 模型能力。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeepSeekModelCapabilities {
    pub model: &'static str,
    pub context_window: usize,
    pub default_max_tokens: u32,
    pub supports_tool_calling: bool,
    pub supports_reasoning_effort: bool,
    pub compaction_threshold_percent: usize,
}

impl DeepSeekModelCapabilities {
    pub fn for_model(model: &str) -> Self {
        match model {
            "deepseek-reasoner" => Self {
                model: "deepseek-reasoner",
                context_window: 64_000,
                default_max_tokens: 4096,
                supports_tool_calling: true,
                supports_reasoning_effort: true,
                compaction_threshold_percent: 75,
            },
            "deepseek-chat" => Self::deepseek_chat(),
            _ => Self::deepseek_chat(),
        }
    }

    pub const fn deepseek_chat() -> Self {
        Self {
            model: "deepseek-chat",
            context_window: 64_000,
            default_max_tokens: 4096,
            supports_tool_calling: true,
            supports_reasoning_effort: false,
            compaction_threshold_percent: 80,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_chat_defaults_for_unknown_model() {
        let caps = DeepSeekModelCapabilities::for_model("custom-deepseek-compatible");

        assert_eq!(caps.model, "deepseek-chat");
        assert_eq!(caps.context_window, 64_000);
        assert!(caps.supports_tool_calling);
    }

    #[test]
    fn reasoner_uses_lower_compaction_threshold() {
        let caps = DeepSeekModelCapabilities::for_model("deepseek-reasoner");

        assert!(caps.supports_reasoning_effort);
        assert_eq!(caps.compaction_threshold_percent, 75);
    }
}
