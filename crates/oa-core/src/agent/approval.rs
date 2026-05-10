//! 审批通道类型定义。

use serde::{Deserialize, Serialize};

/// 审批动作 — 前端通过 Tauri 命令传给引擎
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalAction {
    /// 拒绝
    Deny,
    /// 批准，保持当前模式
    Approve,
    /// 批准并切换到 Auto 模式
    ApproveAndSwitchToAuto,
}
