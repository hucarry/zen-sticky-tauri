pub mod actions;
pub mod commands;
pub mod crypto;
pub mod datetime;
pub mod markup;
pub mod migrate;
pub mod models;
pub mod storage;

use commands::AppStateWrapper;
use chrono::Local;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let now = Local::now().naive_local();
    let outcome = storage::load_app_state(now);
    // outcome.warning 此前被直接丢弃 —— "数据文件损坏，已回退到备份" 这类信息
    // 恰恰是最需要让用户知道的。交给 get_initial_data 在首帧带给前端。
    let app_state_wrapper = AppStateWrapper::new(outcome.state, outcome.warning);

    tauri::Builder::default()
        .manage(app_state_wrapper)
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_data,
            commands::set_active_category,
            commands::next_theme,
            commands::set_theme,
            commands::toggle_pin,
            commands::add_todo,
            commands::toggle_todo,
            commands::delete_todo,
            commands::update_todo_text,
            commands::set_todo_due,
            commands::toggle_todo_pin,
            commands::move_todo,
            commands::reorder_todo,
            commands::clear_completed,
            commands::toggle_completed_collapsed,
            commands::toggle_subtasks_collapsed,
            commands::add_subtask,
            commands::toggle_subtask,
            commands::delete_subtask,
            commands::update_subtask_text,
            commands::create_category,
            commands::delete_category,
            commands::rename_category,
            commands::move_category,
            commands::update_memo,
            commands::unlock_secret,
            commands::set_secret_pin,
            commands::update_secret_memo,
            commands::lock_secret,
            commands::set_timeline_scope,
            commands::set_timeline_period,
            commands::add_timeline_item,
            commands::get_timeline_groups,
            commands::get_timeline_presets,
            commands::get_picker_presets,
            commands::get_month_grid,
            commands::export_backup,
            commands::import_backup,
            commands::undo,
            commands::close_window,
            commands::minimize_window,
            commands::start_dragging,
            commands::get_window_dock_info,
            commands::set_window_dock_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
