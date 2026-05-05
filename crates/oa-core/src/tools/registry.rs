//! 工具注册表。
//!
//! 管理所有注册的工具，支持按名称查找、列出所有定义、
//! 以及通过工具名称和参数执行工具。

use serde_json::Value;
use std::collections::HashMap;

use super::trait_def::{Tool, ToolContext, ToolDefinition, ToolOutput};

/// 工具注册表，管理所有已注册的工具
pub struct ToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
}

impl ToolRegistry {
    /// 创建空的工具注册表
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    /// 注册一个工具
    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        self.tools.insert(tool.name().to_string(), Box::new(tool));
    }

    /// 按名称获取工具
    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(|t| t.as_ref())
    }

    /// 获取所有工具定义（用于发送给 LLM）
    pub fn all_definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values().map(|t| t.to_definition()).collect()
    }

    /// 执行指定工具（传入运行时上下文）
    pub async fn execute(&self, name: &str, ctx: ToolContext, args: Value) -> ToolOutput {
        match self.get(name) {
            Some(tool) => tool.call(ctx, args).await,
            None => ToolOutput {
                content: format!("未知工具：{name}"),
                is_error: true,
            },
        }
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
