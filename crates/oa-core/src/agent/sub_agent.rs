//! 子 Agent 类型定义、配置和执行逻辑。
//!
//! 子 Agent 由主 AgentEngine 通过 agent 工具调度，
//! 运行在受限工具集和独立上下文中。

/// 子 Agent 类型
#[derive(Debug, Clone)]
pub enum SubAgentType {
    /// 全部工具（不含 agent 自身，防递归）
    GeneralPurpose,
    /// 只读工具
    Explore,
    /// 不含 Edit/Write
    Plan,
}

impl SubAgentType {
    /// 可用的工具名称列表（空切片 = 全部可用）
    pub fn allowed_tools(&self) -> &'static [&'static str] {
        match self {
            SubAgentType::GeneralPurpose => &[],
            SubAgentType::Explore => &[
                "read_file",
                "grep",
                "glob",
                "list_dir",
                "web_search",
                "web_fetch",
            ],
            SubAgentType::Plan => &[
                "read_file",
                "grep",
                "glob",
                "list_dir",
                "web_search",
                "web_fetch",
                "bash",
                "manage_todo_list",
            ],
        }
    }

    pub fn system_prompt_suffix(&self) -> &'static str {
        match self {
            SubAgentType::GeneralPurpose => SUBAGENT_GENERAL_PROMPT,
            SubAgentType::Explore => SUBAGENT_EXPLORE_PROMPT,
            SubAgentType::Plan => SUBAGENT_PLAN_PROMPT,
        }
    }
}

/// 子 Agent 执行结果
pub struct SubAgentResult {
    pub output: String,
    pub is_error: bool,
    pub tool_calls: u32,
    pub elapsed_ms: u64,
}

const SUBAGENT_GENERAL_PROMPT: &str = r#"
## 子 Agent 模式
你是主 Agent 派来的子 Agent，负责执行特定任务。
- 只做任务描述中要求的工作，不要多做
- 完成后直接返回结果，不需要向用户确认
- 你无法看到主对话上下文，所有必要信息已在任务描述中
- 不要使用 Agent 工具（禁止递归创建子 Agent）
"#;

const SUBAGENT_EXPLORE_PROMPT: &str = r#"
## 探索 Agent 模式
你是代码探索 Agent，负责搜索和定位代码。
- 只有只读工具（read_file, grep, glob, list_dir, web_search, web_fetch）
- 不能修改文件或执行 shell 命令
- 返回简洁报告：文件路径、行号、关键代码片段
- 直接搜索并报告，不需要确认
"#;

const SUBAGENT_PLAN_PROMPT: &str = r#"
## 规划 Agent 模式
你是软件架构 Agent，负责设计方案。
- 可以读取代码、搜索、执行只读 bash 命令
- 不能编辑或写入文件
- 输出结构化实现计划（步骤、涉及文件、潜在风险）
"#;
