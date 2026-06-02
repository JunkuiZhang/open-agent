//! 工具注册表。
//!
//! 管理所有注册的工具，支持按名称查找、列出所有定义、
//! 以及通过工具名称和参数执行工具。

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

use super::trait_def::{Tool, ToolContext, ToolDefinition, ToolMetadata, ToolOutput};

/// 工具注册表，管理所有已注册的工具
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
    /// 工具元数据缓存（注册时提取，用于快速查询无需虚函数调用）
    metadata: HashMap<String, ToolMetadata>,
}

impl ToolRegistry {
    /// 创建空的工具注册表
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
            metadata: HashMap::new(),
        }
    }

    /// 注册一个工具
    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        let name = tool.name().to_string();
        let meta = ToolMetadata::from_tool(&tool);
        self.tools.insert(name.clone(), Arc::new(tool));
        self.metadata.insert(name, meta);
    }

    /// 创建包含所有内置工具的注册表
    pub fn with_all_tools() -> Self {
        let mut reg = Self::new();
        reg.register(super::ask_user_question::AskUserQuestionTool::new());
        reg.register(super::read_file::ReadFileTool::new());
        reg.register(super::write_file::WriteFileTool::new());
        reg.register(super::edit_file::EditFileTool::new());
        reg.register(super::list_dir::ListDirTool::new());
        reg.register(super::bash::BashTool::new());
        reg.register(super::grep::GrepTool::new());
        reg.register(super::glob::GlobTool::new());
        reg.register(super::project_context::ProjectContextTool::new());
        reg.register(super::web_search::WebSearchTool::new());
        reg.register(super::web_fetch::WebFetchTool::new());
        reg.register(super::task_tracker::ManageTodoListTool::new());
        reg.register(super::enter_plan_mode::EnterPlanModeTool::new());
        reg.register(super::exit_plan_mode::ExitPlanModeTool::new());
        reg.register(super::plan_write::PlanWriteTool::new());
        reg.register(super::agent::AgentTool::new());
        reg.register(super::skill::SkillTool::new());
        reg
    }

    /// 创建不含 project_context 工具的基础注册表（无 workspace 时使用）
    pub fn with_basic_tools() -> Self {
        let mut reg = Self::new();
        reg.register(super::ask_user_question::AskUserQuestionTool::new());
        reg.register(super::read_file::ReadFileTool::new());
        reg.register(super::write_file::WriteFileTool::new());
        reg.register(super::edit_file::EditFileTool::new());
        reg.register(super::list_dir::ListDirTool::new());
        reg.register(super::bash::BashTool::new());
        reg.register(super::grep::GrepTool::new());
        reg.register(super::glob::GlobTool::new());
        reg.register(super::web_search::WebSearchTool::new());
        reg.register(super::web_fetch::WebFetchTool::new());
        reg.register(super::task_tracker::ManageTodoListTool::new());
        reg.register(super::enter_plan_mode::EnterPlanModeTool::new());
        reg.register(super::exit_plan_mode::ExitPlanModeTool::new());
        reg.register(super::plan_write::PlanWriteTool::new());
        reg.register(super::agent::AgentTool::new());
        reg.register(super::skill::SkillTool::new());
        reg
    }

    /// 按名称获取工具
    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(|t| t.as_ref())
    }

    /// 获取所有工具定义（用于发送给 LLM）
    pub fn all_definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values().map(|t| t.to_definition()).collect()
    }

    /// 返回仅包含指定工具的新注册表（用于子 Agent 工具限制）
    /// 空 allowed 表示全部工具可用
    pub fn filter(&self, allowed: &[&str]) -> Self {
        let mut tools = HashMap::new();
        let mut metadata = HashMap::new();
        for (name, tool) in &self.tools {
            if allowed.contains(&name.as_str()) {
                if let Some(meta) = self.metadata.get(name) {
                    metadata.insert(name.clone(), meta.clone());
                }
                tools.insert(name.clone(), Arc::clone(tool));
            }
        }
        Self { tools, metadata }
    }

    /// 获取工具元数据（用于权限检查和 UI 渲染，无需虚函数调用）
    pub fn get_metadata(&self, name: &str) -> Option<&ToolMetadata> {
        self.metadata.get(name)
    }

    /// 获取所有工具的元数据
    pub fn all_metadata(&self) -> Vec<&ToolMetadata> {
        self.metadata.values().collect()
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
