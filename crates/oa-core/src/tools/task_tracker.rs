//! 任务管理工具 — manage_todo_list
//!
//! 帮助模型维护和跟踪多步骤任务的清单。

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

use super::trait_def::{Tool, ToolContext, ToolOutput};

/// Task 数据模型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub status: String,
}

pub fn tasks_file_path(workspace: &std::path::Path) -> PathBuf {
    workspace.join(".open-agent").join("tasks.json")
}

pub fn load_tasks(workspace: &std::path::Path) -> Result<Vec<Task>, String> {
    let path = tasks_file_path(workspace);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(&path).map_err(|e| format!("读取任务文件失败：{e}"))?;
    if content.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&content).map_err(|e| format!("解析任务文件失败：{e}"))
}

pub fn save_tasks(workspace: &std::path::Path, tasks: &[Task]) -> Result<(), String> {
    let path = tasks_file_path(workspace);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let content = serde_json::to_string_pretty(tasks).map_err(|e| format!("序列化失败：{e}"))?;
    std::fs::write(&path, content).map_err(|e| format!("写入任务文件失败：{e}"))?;
    Ok(())
}

pub struct ManageTodoListTool;

impl ManageTodoListTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Tool for ManageTodoListTool {
    fn name(&self) -> &'static str {
        "manage_todo_list"
    }

    fn description(&self) -> &'static str {
        "管理用于跟踪编码会话进度和规划任务的todo列表。\n\
        \n\
        何时使用：\n\
        - 需要规划和跟踪多步复杂任务时\n\
        - 当收到包含多个步骤的新指令时\n\
        - 开始处理任何todo之前（标记为 in-progress）\n\
        - 每完成一个todo之后立即（将该项标记为 completed）\n\
        \n\
        重要：你必须传入所有的任务列表（包括旧的任务和新任务）。如果你把全部任务标记为了completed状态，那么整个任务列表就会被清空（这意味着这一批宏大的工作已完结）。"
    }

    fn schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "todoList": {
                    "type": "array",
                    "description": "完整的任务列表。必须包含所有条目——既包括现有的，也包括新增的。如果所有的任务完成了，此列表可以留空，表示清空任务。",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string", "description": "唯一标识符（例如1, 2, 3...）" },
                            "title": { "type": "string", "description": "简短的行动任务标题" },
                            "status": {
                                "type": "string",
                                "enum": ["not-started", "in-progress", "completed"],
                                "description": "任务状态"
                            }
                        },
                        "required": ["id", "title", "status"]
                    }
                }
            },
            "required": ["todoList"]
        })
    }

    fn is_read_only(&self) -> bool {
        false
    }

    async fn call(&self, ctx: ToolContext, args: Value) -> ToolOutput {
        let list = args.get("todoList").and_then(|v| v.as_array());
        if list.is_none() {
            return ToolOutput::error("缺少必填参数或格式错误：todoList");
        }

        let mut tasks = Vec::new();
        for item in list.unwrap() {
            if let Ok(task) = serde_json::from_value::<Task>(item.clone()) {
                tasks.push(task);
            }
        }

        let all_done = !tasks.is_empty() && tasks.iter().all(|t| t.status == "completed");

        let final_tasks = if all_done { Vec::new() } else { tasks.clone() };

        if let Err(e) = save_tasks(&ctx.workspace_root, &final_tasks) {
            return ToolOutput::error(e);
        }

        if all_done {
            ToolOutput::success("所有任务已完成，任务列表已清空。")
        } else {
            ToolOutput::success(format!(
                "任务列表已更新，目前有 {} 项任务。",
                final_tasks.len()
            ))
        }
    }
}
