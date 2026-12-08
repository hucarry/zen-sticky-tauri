pub mod actions;
pub mod commands;
pub mod crypto;
pub mod datetime;
pub mod migrate;
pub mod models;
pub mod storage;
pub mod tray;

use chrono::{Duration, Local, NaiveDateTime};
use commands::AppStateWrapper;
use models::CategoryType;
use std::collections::HashSet;
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

/// 收集刚到期且尚未提醒的待办，纯函数方便单测。
pub(crate) fn collect_due_notifications(
    state: &models::AppState,
    now: NaiveDateTime,
    notified: &mut HashSet<(String, NaiveDateTime)>,
) -> Vec<(String, String)> {
    let window_start = now - Duration::minutes(5);
    let mut due_list = Vec::new();
    for cat in &state.categories {
        if cat.cat_type != CategoryType::Todo {
            continue;
        }
        for item in &cat.todo_items {
            if item.completed {
                continue;
            }
            let Some(due_at) = item.due_at else {
                continue;
            };
            if due_at <= now && due_at >= window_start {
                let key = (item.id.clone(), due_at);
                if notified.insert(key) {
                    due_list.push((cat.name.clone(), item.text.clone()));
                }
            }
        }
    }
    due_list
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let now = Local::now().naive_local();
    let outcome = storage::load_app_state(now);
    // outcome.warning 此前被直接丢弃 —— "数据文件损坏，已回退到备份" 这类信息
    // 恰恰是最需要让用户知道的。交给 get_initial_data 在首帧带给前端。
    let app_state_wrapper = AppStateWrapper::new(outcome.state, outcome.warning);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // 第二次启动时直接唤起已有窗口，避免双实例互相覆盖数据文件。
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state_wrapper)
        .setup(|app| {
            // 注册落盘失败事件推送：前端不再需要在每条 IPC 后轮询 take_save_error。
            let emit_handle = app.handle().clone();
            app.state::<AppStateWrapper>()
                .set_save_error_listener(move |msg| {
                    let _ = emit_handle.emit("save-error", msg);
                });

            // 全局快捷键：Ctrl+Alt+Space 快速呼出 / 隐藏便签窗口
            let toggle_shortcut =
                Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
            if let Err(err) =
                app.global_shortcut()
                    .on_shortcut(toggle_shortcut, |app, _shortcut, event| {
                        if event.state == ShortcutState::Pressed {
                            if let Some(window) = app.get_webview_window("main") {
                                if window.is_visible().unwrap_or(false) {
                                    let _ = window.hide();
                                } else {
                                    let _ = window.show();
                                    let _ = window.unminimize();
                                    let _ = window.set_focus();
                                }
                            }
                        }
                    })
            {
                eprintln!("注册全局快捷键 Ctrl+Alt+Space 失败（可能被其他程序占用）: {err}");
            }

            // 后台到期提醒线程：每 60 秒扫描一次 5 分钟内刚到期的未完成待办
            let notif_handle = app.handle().clone();
            let _ = std::thread::Builder::new()
                .name("zen-due-notifier".to_string())
                .spawn(move || {
                    let mut notified: HashSet<(String, NaiveDateTime)> = HashSet::new();
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(60));
                        let due_items = {
                            let Some(wrapper) = notif_handle.try_state::<AppStateWrapper>() else {
                                continue;
                            };
                            let guard = wrapper.state.lock().unwrap();
                            collect_due_notifications(
                                &guard,
                                Local::now().naive_local(),
                                &mut notified,
                            )
                        };
                        for (cat_name, text) in due_items {
                            let _ = notif_handle
                                .notification()
                                .builder()
                                .title(format!("待办到期 · {cat_name}"))
                                .body(text)
                                .show();
                        }
                    }
                });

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppState, Category, TodoItem};

    #[test]
    fn collect_due_notifications_fires_once_per_due_time() {
        let now = crate::datetime::parse_flexible("2026-08-21T18:00").unwrap();
        let mut cat = Category::new(CategoryType::Todo, "工作", 0);
        cat.todo_items
            .push(TodoItem::new("刚到期", Some(now - Duration::minutes(1))));
        cat.todo_items
            .push(TodoItem::new("还没到", Some(now + Duration::minutes(10))));
        cat.todo_items
            .push(TodoItem::new("太久前逾期", Some(now - Duration::hours(2))));
        let mut done = TodoItem::new("已完成", Some(now - Duration::minutes(1)));
        done.completed = true;
        cat.todo_items.push(done);

        let mut state = AppState::default();
        state.categories.push(cat);
        let mut notified = HashSet::new();

        let first = collect_due_notifications(&state, now, &mut notified);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0], ("工作".to_string(), "刚到期".to_string()));

        // 同一个截止时间不会重复提醒
        let second = collect_due_notifications(&state, now, &mut notified);
        assert!(second.is_empty());
    }
}
