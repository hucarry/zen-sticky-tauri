pub mod actions;
pub mod commands;
pub mod crypto;
pub mod datetime;
pub mod migrate;
pub mod models;
pub mod storage;
pub mod tray;

use chrono::Local;
use commands::AppStateWrapper;
use tauri::{Manager, PhysicalPosition, PhysicalSize};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let now = Local::now().naive_local();
    let outcome = storage::load_app_state(now);
    // outcome.warning 此前被直接丢弃 —— "数据文件损坏，已回退到备份" 这类信息
    // 恰恰是最需要让用户知道的。交给 get_initial_data 在首帧带给前端。
    let app_state_wrapper = AppStateWrapper::new(outcome.state, outcome.warning);

    tauri::Builder::default()
        .manage(app_state_wrapper)
        .setup(|app| {
            // 初始化系统托盘
            if let Err(err) = tray::setup_tray(app.handle()) {
                eprintln!("Failed to setup system tray: {err}");
            }

            // 置顶此前只在 toggle_pin 里生效过一次。is_pinned 会被加载回状态、
            // 图钉图标也会显示为激活，但窗口实际不置顶 —— 用户重启后的第一次
            // 点击是在「取消」一个从未生效的置顶。窗口属性得在启动时补上。
            let pinned = app
                .state::<AppStateWrapper>()
                .state
                .lock()
                .unwrap()
                .is_pinned;
            if pinned {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_always_on_top(true);
                }
            }

            let geometry = app
                .state::<AppStateWrapper>()
                .state
                .lock()
                .unwrap()
                .window_geometry;
            if let (Some(window), Some(geometry)) = (app.get_webview_window("main"), geometry) {
                let _ = window.set_size(PhysicalSize::new(
                    geometry.width.max(50),
                    geometry.height.max(200),
                ));
                let _ = window.set_position(PhysicalPosition::new(geometry.x, geometry.y));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // 点击窗口右上角关闭或 Alt+F4 时隐藏至托盘常驻，避免误退出
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_data,
            commands::take_save_error,
            commands::set_active_category,
            commands::next_theme,
            commands::set_theme,
            commands::set_category_theme,
            commands::toggle_pin,
            commands::add_todo,
            commands::toggle_todo,
            commands::delete_todo,
            commands::update_todo_text,
            commands::set_todo_due,
            commands::toggle_todo_pin,
            commands::move_todo,
            commands::move_todo_to_category,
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
            commands::toggle_timeline_tab,
            commands::toggle_secret_tab,
            commands::rename_category,
            commands::move_category,
            commands::update_memo,
            commands::unlock_secret,
            commands::get_secret_text,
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
            commands::reset_to_seed,
            commands::close_window,
            commands::exit_app,
            commands::minimize_window,
            commands::start_dragging,
            commands::save_window_geometry,
            commands::get_window_dock_info,
            commands::set_window_dock_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
