use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalSize, Runtime, WebviewWindow,
};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;

use crate::commands::{persist_window_geometry, AppStateWrapper};
use crate::models::Geometry;
use crate::storage;

pub const TRAY_ID: &str = "zen-sticky-tray";

// 调试菜单显隐控制开关（默认在 debug 模式开启，release 模式可由用户在托盘切换）
static SHOW_DEBUG_MENU: AtomicBool = AtomicBool::new(cfg!(debug_assertions));

pub fn is_debug_menu_enabled() -> bool {
    SHOW_DEBUG_MENU.load(Ordering::Relaxed)
}

pub fn set_debug_menu_enabled(enabled: bool) {
    SHOW_DEBUG_MENU.store(enabled, Ordering::Relaxed);
}

/// 构建托盘菜单
pub fn build_tray_menu<R: Runtime>(app: &AppHandle<R>) -> Result<Menu<R>, tauri::Error> {
    let show_debug = SHOW_DEBUG_MENU.load(Ordering::Relaxed);

    let toggle_visible = MenuItem::with_id(
        app,
        "tray_toggle_visible",
        "👁️ 显示 / 隐藏便签",
        true,
        None::<String>,
    )?;
    let toggle_pin = MenuItem::with_id(
        app,
        "tray_toggle_pin",
        "📌 切换窗口置顶",
        true,
        None::<String>,
    )?;
    let lock_secret = MenuItem::with_id(
        app,
        "tray_lock_secret",
        "🔒 锁定私密便签",
        true,
        None::<String>,
    )?;
    let autostart_enabled = app.autolaunch().is_enabled().unwrap_or(false);
    let toggle_autostart = CheckMenuItem::with_id(
        app,
        "tray_toggle_autostart",
        "🚀 开机自动启动",
        true,
        autostart_enabled,
        None::<String>,
    )?;
    let sep1 = PredefinedMenuItem::separator(app)?;

    let toggle_debug_item = CheckMenuItem::with_id(
        app,
        "tray_toggle_debug_mode",
        "🛠️ 启用调试菜单",
        true,
        show_debug,
        None::<String>,
    )?;

    let mut items: Vec<Box<dyn tauri::menu::IsMenuItem<R>>> = vec![
        Box::new(toggle_visible),
        Box::new(toggle_pin),
        Box::new(lock_secret),
        Box::new(toggle_autostart),
        Box::new(sep1),
    ];

    if show_debug {
        let devtools = MenuItem::with_id(
            app,
            "tray_debug_devtools",
            "🔍 打开 DevTools 调试控制台",
            true,
            None::<String>,
        )?;
        let reload = MenuItem::with_id(
            app,
            "tray_debug_reload",
            "🔄 强制重载前端页面 (Reload)",
            true,
            None::<String>,
        )?;
        let open_data_dir = MenuItem::with_id(
            app,
            "tray_debug_open_dir",
            "📁 打开数据存储目录 (Explorer)",
            true,
            None::<String>,
        )?;
        let reset_seed = MenuItem::with_id(
            app,
            "tray_debug_reset_seed",
            "🌱 重置为初始数据（会清空全部便签）",
            true,
            None::<String>,
        )?;
        let reset_window = MenuItem::with_id(
            app,
            "tray_debug_reset_window",
            "🪟 复位窗口位置与尺寸 (328x440 居中)",
            true,
            None::<String>,
        )?;
        let dump_state = MenuItem::with_id(
            app,
            "tray_debug_dump_state",
            "📄 控制台打印当前 State JSON",
            true,
            None::<String>,
        )?;

        let debug_submenu = Submenu::with_items(
            app,
            "🛠️ 开发者调试工具",
            true,
            &[
                &devtools,
                &reload,
                &open_data_dir,
                &reset_seed,
                &reset_window,
                &dump_state,
            ],
        )?;

        items.push(Box::new(debug_submenu));
    }

    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "tray_quit", "❌ 退出 Zen Sticky", true, None::<String>)?;

    items.push(Box::new(toggle_debug_item));
    items.push(Box::new(sep2));
    items.push(Box::new(quit));

    let item_refs: Vec<&dyn tauri::menu::IsMenuItem<R>> =
        items.iter().map(|b| b.as_ref()).collect();

    Menu::with_items(app, &item_refs)
}

/// 切换调试菜单显示状态并热更新托盘
pub fn toggle_debug_menu<R: Runtime>(app: &AppHandle<R>) {
    let current = SHOW_DEBUG_MENU.load(Ordering::Relaxed);
    SHOW_DEBUG_MENU.store(!current, Ordering::Relaxed);

    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

/// 创建系统托盘图标
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> Result<TrayIcon<R>, tauri::Error> {
    let menu = build_tray_menu(app)?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Zen Sticky 桌面便签")
        .menu(&menu)
        .show_menu_on_left_click(false);

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    toggle_window_visibility(&window);
                }
            }
        })
        .on_menu_event(|app, event| {
            handle_tray_menu_event(app, event.id.as_ref());
        })
        .build(app)
}

/// 切换窗口显隐与焦点
fn toggle_window_visibility<R: Runtime>(window: &WebviewWindow<R>) {
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
    } else {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 处理托盘菜单点击事件
fn handle_tray_menu_event<R: Runtime>(app: &AppHandle<R>, menu_id: &str) {
    match menu_id {
        "tray_toggle_visible" => {
            if let Some(window) = app.get_webview_window("main") {
                toggle_window_visibility(&window);
            }
        }
        "tray_toggle_pin" => {
            if let Some(state_wrapper) = app.try_state::<AppStateWrapper>() {
                let (is_pinned, wire) = {
                    let mut guard = state_wrapper.state.lock().unwrap();
                    guard.is_pinned = !guard.is_pinned;
                    (guard.is_pinned, guard.for_ipc())
                };
                state_wrapper.persist_latest();

                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_always_on_top(is_pinned);
                }
                let _ = app.emit("state-refreshed", wire);
            }
        }
        "tray_lock_secret" => {
            if let Some(state_wrapper) = app.try_state::<AppStateWrapper>() {
                let mut guard = state_wrapper.state.lock().unwrap();
                let idx = guard.active_index;
                let mut locked_id = None;
                if let Some(cat) = guard.categories.get_mut(idx) {
                    cat.lock();
                    locked_id = Some(cat.id.clone());
                }
                if let Some(id) = locked_id {
                    state_wrapper.forget_session_key(&id);
                }
                let wire = guard.for_ipc();
                drop(guard);
                let _ = app.emit("state-refreshed", wire);
            }
        }
        "tray_toggle_autostart" => {
            let manager = app.autolaunch();
            let enabled = manager.is_enabled().unwrap_or(false);
            let res = if enabled {
                manager.disable()
            } else {
                manager.enable()
            };
            if let Err(err) = res {
                eprintln!("切换开机自启失败: {err}");
            }
            if let Some(tray) = app.tray_by_id(TRAY_ID) {
                if let Ok(menu) = build_tray_menu(app) {
                    let _ = tray.set_menu(Some(menu));
                }
            }
        }
        "tray_toggle_debug_mode" => {
            toggle_debug_menu(app);
        }
        "tray_debug_devtools" => {
            if let Some(window) = app.get_webview_window("main") {
                if window.is_devtools_open() {
                    window.close_devtools();
                } else {
                    window.open_devtools();
                }
            }
        }
        "tray_debug_reload" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval("window.location.reload()");
            }
        }
        "tray_debug_open_dir" => {
            let dir = storage::get_storage_dir();
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("explorer").arg(dir).spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("open").arg(dir).spawn();
            }
            #[cfg(target_os = "linux")]
            {
                let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
            }
        }
        "tray_debug_reset_seed" => {
            // 这里过去直接改写受管状态并立刻落盘：release 版只要在托盘打开调试菜单，
            // 一次误点就能清空全部便签 —— 没有确认，也没有撤销（它绕开了 undo 栈）。
            // 现在托盘只负责把窗口叫到前面、请前端弹确认框，真正的重置走
            // commands::reset_to_seed，那条路径会先压一份撤销快照。
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
            let _ = app.emit("tray-request-reset-seed", ());
        }
        "tray_debug_reset_window" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_size(PhysicalSize::new(328, 440));
                let _ = window.center();
                if let (Ok(position), Ok(size), Some(state_wrapper)) = (
                    window.outer_position(),
                    window.outer_size(),
                    app.try_state::<AppStateWrapper>(),
                ) {
                    {
                        let mut guard = state_wrapper.state.lock().unwrap();
                        guard.window_geometry = Some(Geometry {
                            x: position.x,
                            y: position.y,
                            width: size.width,
                            height: size.height,
                        });
                    }
                    state_wrapper.persist_latest();
                }
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        "tray_debug_dump_state" => {
            if let Some(state_wrapper) = app.try_state::<AppStateWrapper>() {
                let guard = state_wrapper.state.lock().unwrap();
                let json = serde_json::to_string_pretty(&guard.for_ipc())
                    .unwrap_or_else(|e| format!("Error serializing state: {e}"));
                println!("=== [DEBUG] AppState Dump ===\n{json}\n=============================");
            }
        }
        "tray_quit" => {
            if let (Some(state_wrapper), Some(window)) = (
                app.try_state::<AppStateWrapper>(),
                app.get_webview_window("main"),
            ) {
                let _ = persist_window_geometry(&window, &state_wrapper);
            }
            app.exit(0);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_debug_menu_toggle() {
        let initial = is_debug_menu_enabled();
        set_debug_menu_enabled(!initial);
        assert_eq!(is_debug_menu_enabled(), !initial);
        set_debug_menu_enabled(initial);
        assert_eq!(is_debug_menu_enabled(), initial);
    }
}
