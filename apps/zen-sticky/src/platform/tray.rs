use crate::platform::{autostart, window};
use crate::vm::ViewModel;
use crate::{Bridge, MainWindow};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use slint::{ComponentHandle, Weak};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use zen_core::{storage, Store};

static SHOW_DEBUG_MENU: AtomicBool = AtomicBool::new(cfg!(debug_assertions));

pub struct TrayHandle {
    _tray: TrayIcon,
}

fn load_tray_icon() -> tray_icon::Icon {
    #[cfg(windows)]
    {
        if let Ok(icon) = tray_icon::Icon::from_resource(1, Some((32, 32))) {
            return icon;
        }
    }
    // 兜底：32x32 紫罗兰纯色图标
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for _ in 0..32 * 32 {
        rgba.extend_from_slice(&[139, 92, 246, 255]);
    }
    tray_icon::Icon::from_rgba(rgba, 32, 32).expect("fallback tray icon")
}

fn build_menu() -> Result<Menu, muda::Error> {
    let show_debug = SHOW_DEBUG_MENU.load(Ordering::Relaxed);
    let menu = Menu::new();

    let toggle_visible = MenuItem::with_id("tray_toggle_visible", "👁️ 显示 / 隐藏便签", true, None);
    let toggle_pin = MenuItem::with_id("tray_toggle_pin", "📌 切换窗口置顶", true, None);
    let lock_secret = MenuItem::with_id("tray_lock_secret", "🔒 锁定私密便签", true, None);
    let toggle_autostart = CheckMenuItem::with_id(
        "tray_toggle_autostart",
        "🚀 开机自动启动",
        true,
        autostart::is_enabled(),
        None,
    );

    menu.append_items(&[
        &toggle_visible,
        &toggle_pin,
        &lock_secret,
        &toggle_autostart,
        &PredefinedMenuItem::separator(),
    ])?;

    if show_debug {
        let open_dir = MenuItem::with_id("tray_debug_open_dir", "📁 打开数据存储目录", true, None);
        let reset_seed = MenuItem::with_id(
            "tray_debug_reset_seed",
            "🌱 重置为初始数据（会清空全部便签）",
            true,
            None,
        );
        let reset_win = MenuItem::with_id(
            "tray_debug_reset_window",
            "🪟 复位窗口位置与尺寸 (328x440 居中)",
            true,
            None,
        );
        let dump = MenuItem::with_id(
            "tray_debug_dump_state",
            "📄 打印当前 State JSON",
            true,
            None,
        );
        let debug_sub = Submenu::with_items(
            "🛠️ 开发者调试工具",
            true,
            &[&open_dir, &reset_seed, &reset_win, &dump],
        )?;
        menu.append(&debug_sub)?;
    }

    let toggle_debug = CheckMenuItem::with_id(
        "tray_toggle_debug_mode",
        "🛠️ 启用调试菜单",
        true,
        show_debug,
        None,
    );
    let quit = MenuItem::with_id("tray_quit", "❌ 退出 Zen Sticky", true, None);
    menu.append_items(&[&toggle_debug, &PredefinedMenuItem::separator(), &quit])?;

    Ok(menu)
}

pub fn setup_tray(
    weak: Weak<MainWindow>,
    store: Arc<Store>,
    vm: Rc<RefCell<ViewModel>>,
) -> Option<TrayHandle> {
    let menu = build_menu().ok()?;
    let tray = TrayIconBuilder::new()
        .with_tooltip("Zen Sticky 桌面便签")
        .with_menu(Box::new(menu))
        .with_icon(load_tray_icon())
        .with_menu_on_left_click(false)
        .build()
        .ok()?;

    // 托盘左键单击：显隐切换
    let weak_click = weak.clone();
    TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = ev
        {
            let w = weak_click.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(win) = w.upgrade() {
                    window::toggle_visibility(&win);
                }
            });
        }
    }));

    // 托盘菜单点击
    // 通过 Rc<RefCell<ViewModel>> 不能跨线程，因此只传 Weak + Arc<Store> 进回调，
    // 在 invoke_from_event_loop 里用 thread_local 或主循环回调触发同步。
    let tray_id = tray.id().clone();
    let _ = tray_id;
    // 用 channel 通知 UI 线程处理需要更新 ViewModel 的托盘动作
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
        let _ = tx.send(ev.id.0);
    }));

    let weak_menu = weak;
    let store_menu = store;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(60),
        move || {
            while let Ok(id) = rx.try_recv() {
                let Some(win) = weak_menu.upgrade() else {
                    continue;
                };
                handle_menu_action(&id, &win, &store_menu, &vm);
            }
        },
    );
    // 让 timer 随程序生命周期常驻
    std::mem::forget(timer);

    Some(TrayHandle { _tray: tray })
}

fn handle_menu_action(id: &str, win: &MainWindow, store: &Arc<Store>, vm: &Rc<RefCell<ViewModel>>) {
    match id {
        "tray_toggle_visible" => window::toggle_visibility(win),
        "tray_toggle_pin" => {
            store.toggle_window_pinned();
            vm.borrow_mut().sync(win, store, false);
        }
        "tray_lock_secret" => {
            store.lock_active_secret();
            let bridge = win.global::<Bridge>();
            bridge.set_secret_text("".into());
            vm.borrow_mut().sync(win, store, true);
        }
        "tray_toggle_autostart" => {
            if let Err(err) = autostart::toggle() {
                eprintln!("切换开机自启失败: {err}");
            }
        }
        "tray_toggle_debug_mode" => {
            let cur = SHOW_DEBUG_MENU.load(Ordering::Relaxed);
            SHOW_DEBUG_MENU.store(!cur, Ordering::Relaxed);
        }
        "tray_debug_open_dir" => {
            let dir = storage::get_storage_dir();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("explorer").arg(dir).spawn();
        }
        "tray_debug_reset_seed" => {
            window::show_and_focus(win);
            win.global::<Bridge>().set_show_reset_confirm(true);
        }
        "tray_debug_reset_window" => {
            window::reset_window_centered(win);
            if let Some(geom) = window::read_geometry(win) {
                store.set_window_geometry(geom);
            }
        }
        "tray_debug_dump_state" => {
            let snap = store.ipc_snapshot();
            if let Ok(json) = serde_json::to_string_pretty(&snap) {
                println!("=== [DEBUG] AppState Dump ===\n{json}\n=============================");
            }
        }
        "tray_quit" => {
            win.invoke_flush_active_editors();
            if let Some(geom) = window::read_geometry(win) {
                store.set_window_geometry(geom);
            }
            store.persist_latest();
            let _ = slint::quit_event_loop();
        }
        _ => {}
    }
}
