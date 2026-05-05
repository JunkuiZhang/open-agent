//! Agent 状态机。
//!
//! 定义 Agent 在运行过程中的所有可能状态及其转换规则。
//!
//! 状态流转：Idle → Thinking → ExecutingTool → Responding → Done / Error

use std::time::Instant;
use uuid::Uuid;

/// Agent 运行状态
#[derive(Debug, Clone, PartialEq)]
pub enum AgentState {
    /// 空闲，等待用户输入
    Idle,
    /// 正在请求 LLM
    Thinking {
        /// 当前请求 ID
        request_id: Uuid,
        /// 请求开始时间
        start_time: Instant,
        /// 已发送的消息数
        message_count: usize,
        /// 本轮的已执行工具数
        tool_round: u32,
    },
    /// 正在执行工具
    ExecutingTool {
        /// 工具调用 ID
        tool_call_id: String,
        /// 工具名称
        tool_name: String,
        /// 工具轮次
        tool_round: u32,
        /// 开始时间
        start_time: Instant,
    },
    /// 正在生成最终回复
    Responding,
    /// 生成完成
    Done {
        /// 耗时（毫秒）
        elapsed_ms: u64,
    },
    /// 发生错误
    Error {
        /// 错误信息
        message: String,
        /// 是否可恢复（可重试）
        recoverable: bool,
    },
}

impl AgentState {
    /// 是否允许取消操作
    pub fn can_cancel(&self) -> bool {
        matches!(
            self,
            AgentState::Thinking { .. } | AgentState::ExecutingTool { .. }
        )
    }

    /// 是否处于活跃状态（正在处理中）
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            AgentState::Thinking { .. }
                | AgentState::ExecutingTool { .. }
                | AgentState::Responding
        )
    }

    /// 状态的展示文本
    pub fn description(&self) -> &'static str {
        match self {
            AgentState::Idle => "空闲",
            AgentState::Thinking { .. } => "思考中...",
            AgentState::ExecutingTool { tool_name, .. } => {
                // 返回静态字符串，避免借用问题
                match tool_name.as_str() {
                    "read_file" => "读取文件中...",
                    "write_file" => "写入文件中...",
                    "edit_file" => "编辑文件中...",
                    "list_dir" => "列出目录中...",
                    "bash" => "执行命令中...",
                    "grep" => "搜索代码中...",
                    "glob" => "查找文件中...",
                    _ => "执行工具中...",
                }
            }
            AgentState::Responding => "生成回复中...",
            AgentState::Done { .. } => "完成",
            AgentState::Error { .. } => "错误",
        }
    }

    /// 获取工具轮次
    pub fn tool_round(&self) -> u32 {
        match self {
            AgentState::Thinking { tool_round, .. } => *tool_round,
            AgentState::ExecutingTool { tool_round, .. } => *tool_round,
            _ => 0,
        }
    }
}

impl Default for AgentState {
    fn default() -> Self {
        AgentState::Idle
    }
}
