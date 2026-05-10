//! 任务跟踪工具 — task_create / task_update / task_list。
//!
//! 帮助模型跟踪多步骤任务的进度。数据存储在 `.open-agent/tasks.jsonl`，
//! 每行一条 JSON 记录，追加写入，简单可靠。

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use uuid::Uuid;

use super::trait_def::{Tool, ToolContext, ToolOutput};

/// 任务状态
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    InProgress,
    Completed,
    Deleted,
}

impl TaskStatus {
    pub fn icon(&self) -> &'static str {
        match self {
            TaskStatus::Pending => "⬜",
            TaskStatus::InProgress => "🔄",
            TaskStatus::Completed => "✅",
            TaskStatus::Deleted => "🗑️",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::InProgress => "in_progress",
            TaskStatus::Completed => "completed",
            TaskStatus::Deleted => "deleted",
        }
    }
}

/// Task 数据模型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub subject: String,
    pub description: String,
    pub status: TaskStatus,
    pub created_at: String,
}

pub fn tasks_file_path(workspace: &std::path::Path) -> PathBuf {
    workspace.join(".open-agent").join("tasks.jsonl")
}

pub fn load_tasks(workspace: &std::path::Path) -> Result<Vec<Task>, String> {
    let path = tasks_file_path(workspace);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(&path).map_err(|e| format!("读取任务文件失败：{e}"))?;
    let mut tasks = Vec::new();
    for line in content.lines() {
        if let Ok(t) = serde_json::from_str::<Task>(line) {
            tasks.push(t);
        } else {
            tracing::warn!("任务文件损坏行：{}", line.chars().take(80).collect::<String>());
        }
    }
    Ok(tasks)
}

fn save_tasks(workspace: &std::path::Path, tasks: &[Task]) -> Result<(), String> {
    let path = tasks_file_path(workspace);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let content: String = tasks
        .iter()
        .map(|t| serde_json::to_string(t).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    // 原子写入：先写临时文件，再 rename，避免崩溃时文件损坏
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, content).map_err(|e| format!("写入任务文件失败：{e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("重命名任务文件失败：{e}"))?;
    Ok(())
}

// ── task_create ──

pub struct TaskCreateTool;

impl TaskCreateTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for TaskCreateTool {
    fn name(&self) -> &'static str {
        "task_create"
    }

    fn description(&self) -> &'static str {
        "创建任务，用于跟踪多步骤工作的进度。\
        \n\n何时使用: 任务需要 3+ 个独立步骤时。\
        \n\n参数: subject（简短标题）、description（具体要做什么）。\
        \n\n创建后状态为 pending。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "subject": { "type": "string", "description": "简短标题" },
                "description": { "type": "string", "description": "具体要做什么" }
            },
            "required": ["subject", "description"]
        })
    }

    fn is_read_only(&self) -> bool {
        false
    }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let subject = args.get("subject").and_then(|v| v.as_str()).unwrap_or("");
        let description = args
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if subject.is_empty() {
            return ToolOutput::error("缺少必填参数：subject");
        }

        let mut tasks = load_tasks(&ctx.workspace_root).unwrap_or_default();
        let task = Task {
            id: Uuid::new_v4().to_string(),
            subject: subject.to_string(),
            description: description.to_string(),
            status: TaskStatus::Pending,
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        let id = task.id.clone();
        let subj = task.subject.clone();
        tasks.push(task);
        match save_tasks(&ctx.workspace_root, &tasks) {
            Ok(()) => ToolOutput::success(format!("任务已创建：{} ({})", id, subj)),
            Err(e) => ToolOutput::error(e),
        }
    }
}

// ── task_update ──

pub struct TaskUpdateTool;

impl TaskUpdateTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for TaskUpdateTool {
    fn name(&self) -> &'static str {
        "task_update"
    }

    fn description(&self) -> &'static str {
        "更新任务状态或删除任务。\
        \n\n参数:\
        \n- taskId: 任务 ID（task_create 返回的）\
        \n- status: pending / in_progress / completed / deleted\
        \n\n重要: 每次调用只更新一个任务。\
        更新成功后会返回确认消息，不要重复更新同一个已完成的任务。\
        完成后立即标记 completed，然后继续下一个任务。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "taskId": { "type": "string", "description": "任务 ID" },
                "status": {
                    "type": "string",
                    "description": "新状态",
                    "enum": ["pending", "in_progress", "completed", "deleted"]
                }
            },
            "required": ["taskId", "status"]
        })
    }

    fn is_read_only(&self) -> bool {
        false
    }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let id = args.get("taskId").and_then(|v| v.as_str()).unwrap_or("");
        let status = args.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if id.is_empty() || status.is_empty() {
            return ToolOutput::error("缺少必填参数：taskId 或 status");
        }

        let mut tasks = load_tasks(&ctx.workspace_root).unwrap_or_default();
        let new_status: TaskStatus = match status {
            "pending" => TaskStatus::Pending,
            "in_progress" => TaskStatus::InProgress,
            "completed" => TaskStatus::Completed,
            "deleted" => TaskStatus::Deleted,
            _ => return ToolOutput::error(format!("无效状态：{status}。有效值：pending, in_progress, completed, deleted")),
        };

        if new_status == TaskStatus::Deleted {
            tasks.retain(|t| t.id != id);
            if let Err(e) = save_tasks(&ctx.workspace_root, &tasks) {
                return ToolOutput::error(e);
            }
            return ToolOutput::success(format!("任务已删除：{id}"));
        }

        let task = match tasks.iter_mut().find(|t| t.id == id) {
            Some(t) => t,
            None => return ToolOutput::error(format!("任务不存在：{id}")),
        };
        task.status = new_status;
        if let Err(e) = save_tasks(&ctx.workspace_root, &tasks) {
            return ToolOutput::error(e);
        }
        ToolOutput::success(format!("任务状态更新：{id} → {status}"))
    }
}

// ── task_list ──

pub struct TaskListTool;

impl TaskListTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for TaskListTool {
    fn name(&self) -> &'static str {
        "task_list"
    }

    fn description(&self) -> &'static str {
        "列出所有任务及状态。\
        \n\n何时使用: 开始新工作时查看已有哪些任务；完成一项后找下一个。\
        \n\n返回: 每个任务的 id、状态、标题。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {},
            "required": []
        })
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let _ = args;
        let tasks = load_tasks(&ctx.workspace_root).unwrap_or_default();
        if tasks.is_empty() {
            return ToolOutput::success("当前没有任务。");
        }
        let lines: Vec<String> = tasks
            .iter()
            .map(|t| {
                format!(
                    "{} [{}] {} — {}",
                    t.status.icon(),
                    t.id.chars().take(8).collect::<String>(),
                    t.status.as_str(),
                    t.subject
                )
            })
            .collect();
        ToolOutput::success(format!(
            "共 {} 个任务：\n\n{}",
            tasks.len(),
            lines.join("\n")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_empty() {
        let tasks = load_tasks(std::path::Path::new("/nonexistent")).unwrap_or_default();
        assert!(tasks.is_empty());
    }
}
