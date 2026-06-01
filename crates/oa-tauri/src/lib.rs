//! Tauri 应用构建器。
//!
//! 负责：初始化 AppState、注册所有命令处理器、配置日志系统、
//! 设置插件（shell、dialog、fs）。

pub mod commands;
pub mod events;
pub mod state;

use crate::state::AppState;
use tauri::Manager;
use tracing_subscriber;

/// 构建并运行 Tauri 应用
pub fn run() {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // 初始化 AppState
    let app_state = AppState::new().expect("应用状态初始化失败");

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(app_state)
        .setup(|app| {
            // 将 AppHandle 绑定到事件发射器
            let state = app.state::<AppState>();
            state.emitter.set_app_handle(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::chat::send_message,
            commands::chat::cancel_generation,
            commands::chat::get_conversation_history,
            commands::chat::list_conversations,
            commands::chat::delete_conversation,
            commands::chat::new_conversation,
            commands::chat::rename_conversation,
            commands::chat::approve_tool,
            commands::chat::deny_tool,
            commands::chat::get_active_context,
            commands::chat::answer_question,
            commands::chat::branch_conversation,
            commands::chat::read_plan_file,
            commands::chat::review_plan,
            commands::chat::get_tasks,
            commands::chat::list_skills,
            commands::config::get_config,
            commands::config::update_config,
            commands::project::get_project_context,
            commands::project::get_git_status,
            commands::tools::list_available_tools,
            commands::tools::execute_tool,
            commands::system::get_system_info,
            commands::workspace::set_workspace,
            commands::workspace::get_workspace,
            commands::workspace::open_folder_dialog,
        ])
        .run(tauri::generate_context!())
        .expect("启动应用失败");
}
