//! Open-Agent Tauri 桌面应用入口。
//!
//! 委托 lib::run() 构造并启动 Tauri 应用。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    oa_tauri::run();
}
