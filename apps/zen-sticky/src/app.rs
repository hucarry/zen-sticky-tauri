use crate::handlers::{self, ToastManager};
use crate::platform::dock::DockController;
use crate::platform::{hotkey, notifier, tray, window};
use crate::vm::{presets_to_vm, ViewModel};
use crate::{Bridge, MainWindow};
use chrono::Local;
use slint::{CloseRequestResponse, ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zen_core::{datetime, Store};

pub fn run(startup_begin: Instant) {
    let store = Arc::new(Store::load_default());
    let win = MainWindow::new().expect("创建主窗口失败");

    let vm = Rc::new(RefCell::new(ViewModel::init(&win)));
    let toasts = Rc::new(RefCell::new(ToastManager::new(Rc::clone(
        &vm.borrow().toasts,
    ))));
    let dock_ctrl = Rc::new(DockController::new());

    // 注册落盘失败实时提示
    {
        let weak_err = win.as_weak();
        store.set_save_error_listener(move |msg| {
            let msg_owned = format!("保存到磁盘失败，改动尚未落盘：{msg}");
            let w = weak_err.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(win) = w.upgrade() {
                    win.global::<Bridge>()
                        .invoke_show_toast_msg(msg_owned.into());
                }
            });
        });
    }

    // 绑定全量 Bridge 回调
    handlers::bind_handlers(
        &win,
        Arc::clone(&store),
        Rc::clone(&vm),
        Rc::clone(&toasts),
        Rc::clone(&dock_ctrl),
    );

    // 注入初始数据与时间轴预设
    {
        let now = Local::now().naive_local();
        let presets = presets_to_vm(datetime::presets(now));
        win.global::<Bridge>()
            .set_timeline_presets(ModelRc::new(VecModel::from(presets)));
        vm.borrow_mut().sync(&win, &store, true);
    }

    // 首次加载期告警（如损坏回退到备份）
    if let Some(warn) = store.take_load_warning() {
        toasts.borrow_mut().show(warn, false);
    }

    // 恢复窗口几何位置与尺寸
    if let Some(geom) = store.read(|s| s.window_geometry) {
        window::restore_geometry(&win, geom);
    }

    // 拦截窗口关闭（点 X 或 Alt+F4 隐藏至托盘，不直接退出）
    {
        let weak_close = win.as_weak();
        win.window().on_close_requested(move || {
            if let Some(w) = weak_close.upgrade() {
                w.invoke_flush_active_editors();
                window::hide_window(&w);
            }
            CloseRequestResponse::KeepWindowShown
        });
    }

    // 首帧渲染完成耗时统计（仅在 debug 或 ZEN_PERF_LOG=1 时打印）
    if cfg!(debug_assertions) || std::env::var_os("ZEN_PERF_LOG").is_some() {
        let logged = Rc::new(RefCell::new(false));
        let logged_ref = Rc::clone(&logged);
        let _ = win.window().set_rendering_notifier(move |state, _| {
            if matches!(state, slint::RenderingState::AfterRendering) && !*logged_ref.borrow() {
                *logged_ref.borrow_mut() = true;
                eprintln!(
                    "[Perf] 冷启动到首帧渲染耗时: {:.2} ms",
                    startup_begin.elapsed().as_secs_f64() * 1000.0
                );
            }
        });
    }

    // 平台能力挂载：托盘、全局快捷键、到期提醒线程
    let _tray_guard = tray::setup_tray(win.as_weak(), Arc::clone(&store), Rc::clone(&vm));
    let _hotkey_guard = hotkey::register_toggle_hotkey(win.as_weak());
    notifier::spawn_due_notifier(Arc::clone(&store));

    // 启动 600ms 后检测是否贴边
    dock_ctrl.schedule_dock_check(&win, &store, 600);

    // 每 60s 刷新一次时间轴与逾期状态（修复方案第 6.3 节）
    let overdue_timer = slint::Timer::default();
    {
        let weak_tick = win.as_weak();
        let s_tick = Arc::clone(&store);
        let v_tick = Rc::clone(&vm);
        overdue_timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(60),
            move || {
                if let Some(w) = weak_tick.upgrade() {
                    v_tick.borrow_mut().sync(&w, &s_tick, false);
                }
            },
        );
    }

    win.show().expect("显示主窗口失败");
    slint::run_event_loop_until_quit().expect("Slint 事件循环异常退出");

    // 退出前确保编辑器防抖内容及几何信息同步落盘
    win.invoke_flush_active_editors();
    if let Some(geom) = window::read_geometry(&win) {
        store.set_window_geometry(geom);
    }
    store.persist_latest();
}
