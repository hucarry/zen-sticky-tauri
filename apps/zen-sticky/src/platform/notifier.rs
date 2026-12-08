use chrono::Local;
use std::collections::HashSet;
use std::sync::Arc;
use zen_core::markup;
use zen_core::notify::collect_due_notifications;
use zen_core::Store;

/// 启动后台到期提醒线程，每 60 秒扫描 5 分钟内刚到期的未完成待办并弹出 Windows Toast。
pub fn spawn_due_notifier(store: Arc<Store>) {
    let _ = std::thread::Builder::new()
        .name("zen-due-notifier".to_string())
        .spawn(move || {
            let mut notified = HashSet::new();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                let due_items = store.read(|state| {
                    collect_due_notifications(state, Local::now().naive_local(), &mut notified)
                });
                for (cat_name, raw_text) in due_items {
                    let clean_body = markup::strip_markers(&raw_text);
                    send_toast(&format!("待办到期 · {cat_name}"), &clean_body);
                }
            }
        });
}

#[cfg(windows)]
fn send_toast(title: &str, body: &str) {
    use tauri_winrt_notification::Toast;
    let _ = Toast::new(Toast::POWERSHELL_APP_ID)
        .title(title)
        .text1(body)
        .show();
}

#[cfg(not(windows))]
fn send_toast(title: &str, body: &str) {
    eprintln!("[Notification] {title}: {body}");
}
