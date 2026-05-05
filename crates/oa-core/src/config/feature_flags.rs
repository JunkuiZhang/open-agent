//! 功能开关运行时检查。
//!
//! 提供 FeatureFlags 上的便捷判断方法，
//! 供各模块在运行时检查功能是否启用。

use super::settings::FeatureFlags;

impl FeatureFlags {
    /// 是否启用流式输出
    pub fn streaming_enabled(&self) -> bool {
        self.streaming
    }

    /// 是否展示工具调用详情
    pub fn show_tool_calls(&self) -> bool {
        self.tool_visualization
    }

    /// 是否自动注入项目上下文
    pub fn workspace_aware(&self) -> bool {
        self.workspace_aware
    }

    /// 是否启用 MCP 支持
    pub fn mcp_enabled(&self) -> bool {
        self.mcp_support
    }

    /// 是否启用多模型切换
    pub fn multi_model_enabled(&self) -> bool {
        self.multi_model
    }
}
