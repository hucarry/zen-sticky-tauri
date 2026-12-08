use crate::platform::window;
use crate::MainWindow;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use slint::Weak;

pub struct HotkeyGuard {
    _manager: GlobalHotKeyManager,
    _hotkey: HotKey,
}

pub fn register_toggle_hotkey(weak: Weak<MainWindow>) -> Option<HotkeyGuard> {
    let manager = match GlobalHotKeyManager::new() {
        Ok(m) => m,
        Err(err) => {
            eprintln!("初始化全局快捷键管理器失败: {err}");
            return None;
        }
    };

    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
    if let Err(err) = manager.register(hotkey) {
        eprintln!("注册全局快捷键 Ctrl+Alt+Space 失败（可能被其他程序占用）: {err}");
        return None;
    }

    let id = hotkey.id();
    GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
        if ev.id == id && ev.state == HotKeyState::Pressed {
            let w_clone = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(win) = w_clone.upgrade() {
                    window::toggle_visibility(&win);
                }
            });
        }
    }));

    Some(HotkeyGuard {
        _manager: manager,
        _hotkey: hotkey,
    })
}
