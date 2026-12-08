pub mod secret;
pub mod window;

pub use secret::*;
pub use window::*;

use crate::actions;
use crate::crypto;
use crate::datetime::{self, DayCell, Preset};
use crate::models::{AppState, CategoryType, PALETTES};
use crate::storage;
use chrono::Local;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{State, WebviewWindow};

type SaveErrorListener = Box<dyn Fn(&str) + Send + Sync>;

/// 后台合并落盘的防抖合并窗口：短时间内连续勾选、拖拽或输入合并成一次原子写 + fsync。
const PERSIST_COALESCE_WINDOW: Duration = Duration::from_millis(150);

#[derive(Default)]
struct PersistSignal {
    dirty: bool,
    shutdown: bool,
}

fn persist_snapshot_with(
    state: &Mutex<AppState>,
    persist_lock: &Mutex<()>,
    save_error: &Mutex<Option<String>>,
    on_save_error: &Mutex<Option<SaveErrorListener>>,
) {
    let _io_guard = persist_lock.lock().unwrap();
    let snapshot = state.lock().unwrap().sanitized_for_disk();
    if let Err(err) = storage::save_app_state(&snapshot) {
        let msg = format!("{err}");
        eprintln!("保存失败：{msg}");
        *save_error.lock().unwrap() = Some(msg.clone());
        if let Some(listener) = on_save_error.lock().unwrap().as_ref() {
            listener(&msg);
        }
    }
}

pub struct AppStateWrapper {
    pub state: Arc<Mutex<AppState>>,
    pub undo_stack: Mutex<VecDeque<AppState>>,
    /// 加载期的告警（数据损坏已回退 / 已重置为默认）。
    pub load_warning: Mutex<Option<String>>,
    /// 最近一次落盘失败，首帧 `get_initial_data` 补报用。
    save_error: Arc<Mutex<Option<String>>>,
    /// 落盘失败的实时通知回调（由 `lib.rs` 在 `setup` 中注册）。
    on_save_error: Arc<Mutex<Option<SaveErrorListener>>>,
    /// 串行化落盘流程：保证后台线程与退出时的同步落盘不竞争且始终落盘最新状态。
    persist_lock: Arc<Mutex<()>>,
    /// 后台合并落盘信号与线程句柄（懒启动，Drop 时优雅退出）。
    persist_signal: Arc<(Mutex<PersistSignal>, Condvar)>,
    persist_worker: Mutex<Option<JoinHandle<()>>>,
    /// 本会话已解锁的私密分类的派生密钥，按分类 id 存。
    session_keys: Mutex<HashMap<String, crypto::SessionKey>>,
    /// 连续输错 PIN 的冷却门。
    unlock_gate: Mutex<UnlockGate>,
    /// 上一次撤销快照的来源标记，用来把连续打字合并成一步。
    undo_mark: Mutex<Option<UndoMark>>,
}

impl Drop for AppStateWrapper {
    fn drop(&mut self) {
        {
            let (lock, cvar) = &*self.persist_signal;
            let mut sig = lock.lock().unwrap();
            sig.shutdown = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.persist_worker.lock().unwrap().take() {
            let _ = handle.join();
        }
    }
}

/// 上一次撤销快照来自哪里、什么时候。
#[derive(Debug)]
struct UndoMark {
    tag: String,
    last: Instant,
    run_started: Instant,
}

const UNDO_COALESCE_WINDOW: Duration = Duration::from_secs(3);
const UNDO_COALESCE_MAX_RUN: Duration = Duration::from_secs(20);

fn coalesces_into_previous(
    last: Option<&UndoMark>,
    tag: &str,
    now: Instant,
    window: Duration,
    max_run: Duration,
) -> bool {
    let Some(mark) = last else {
        return false;
    };
    mark.tag == tag
        && now.saturating_duration_since(mark.last) < window
        && now.saturating_duration_since(mark.run_started) < max_run
}

#[derive(Debug, Default)]
struct UnlockGate {
    fails: u32,
    last_fail: Option<Instant>,
}

const FREE_UNLOCK_ATTEMPTS: u32 = 5;

fn unlock_cooldown(fails: u32) -> Duration {
    if fails < FREE_UNLOCK_ATTEMPTS {
        return Duration::ZERO;
    }
    let steps = (fails - FREE_UNLOCK_ATTEMPTS).min(5);
    Duration::from_secs(1u64 << steps)
}

fn cooldown_remaining(fails: u32, last_fail: Option<Instant>, now: Instant) -> Option<Duration> {
    let wait = unlock_cooldown(fails);
    if wait.is_zero() {
        return None;
    }
    wait.checked_sub(now.saturating_duration_since(last_fail?))
        .filter(|left| !left.is_zero())
}

impl AppStateWrapper {
    pub fn new(initial: AppState, load_warning: Option<String>) -> Self {
        AppStateWrapper {
            state: Arc::new(Mutex::new(initial)),
            undo_stack: Mutex::new(VecDeque::new()),
            load_warning: Mutex::new(load_warning),
            save_error: Arc::new(Mutex::new(None)),
            on_save_error: Arc::new(Mutex::new(None)),
            persist_lock: Arc::new(Mutex::new(())),
            persist_signal: Arc::new((Mutex::new(PersistSignal::default()), Condvar::new())),
            persist_worker: Mutex::new(None),
            session_keys: Mutex::new(HashMap::new()),
            unlock_gate: Mutex::new(UnlockGate::default()),
            undo_mark: Mutex::new(None),
        }
    }

    /// 注册落盘失败的实时通知回调（在 `setup` 中绑定 Tauri `emit`）。
    pub fn set_save_error_listener<F>(&self, listener: F)
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        *self.on_save_error.lock().unwrap() = Some(Box::new(listener));
    }

    /// 安排一次后台合并落盘：命令立即返回，后台线程合并 150ms 内的多次改动后一次写盘。
    pub fn schedule_persist(&self) {
        {
            let mut worker_slot = self.persist_worker.lock().unwrap();
            if worker_slot.is_none() {
                let state = Arc::clone(&self.state);
                let persist_lock = Arc::clone(&self.persist_lock);
                let save_error = Arc::clone(&self.save_error);
                let on_save_error = Arc::clone(&self.on_save_error);
                let signal = Arc::clone(&self.persist_signal);

                if let Ok(handle) = std::thread::Builder::new()
                    .name("zen-persist-worker".to_string())
                    .spawn(move || {
                        let (lock, cvar) = &*signal;
                        loop {
                            let mut sig = lock.lock().unwrap();
                            while !sig.dirty && !sig.shutdown {
                                sig = cvar.wait(sig).unwrap();
                            }
                            if sig.shutdown && !sig.dirty {
                                break;
                            }
                            // 合并短时间内的连续写入；若收到 shutdown 信号则立刻刷盘退出。
                            if !sig.shutdown {
                                let (next_sig, _) =
                                    cvar.wait_timeout(sig, PERSIST_COALESCE_WINDOW).unwrap();
                                sig = next_sig;
                            }
                            if !sig.dirty {
                                if sig.shutdown {
                                    break;
                                }
                                continue;
                            }
                            sig.dirty = false;
                            let should_exit = sig.shutdown;
                            drop(sig);

                            persist_snapshot_with(
                                &state,
                                &persist_lock,
                                &save_error,
                                &on_save_error,
                            );

                            if should_exit {
                                break;
                            }
                        }
                    })
                {
                    *worker_slot = Some(handle);
                } else {
                    drop(worker_slot);
                    self.persist_latest();
                    return;
                }
            }
        }

        let (lock, cvar) = &*self.persist_signal;
        let mut sig = lock.lock().unwrap();
        sig.dirty = true;
        cvar.notify_one();
    }

    /// 立刻同步持久化当前最新状态（用于退出应用、托盘关键操作等必须确认落盘的场景）。
    pub fn persist_latest(&self) {
        {
            let (lock, _) = &*self.persist_signal;
            lock.lock().unwrap().dirty = false;
        }
        persist_snapshot_with(
            &self.state,
            &self.persist_lock,
            &self.save_error,
            &self.on_save_error,
        );
    }

    /// 落盘失败的唯一出口：写 stderr、记进状态（供首帧补报），并实时推送给前端。
    #[cfg(test)]
    fn report_save_error(&self, msg: &str) {
        eprintln!("保存失败：{msg}");
        *self.save_error.lock().unwrap() = Some(msg.to_string());
        if let Some(listener) = self.on_save_error.lock().unwrap().as_ref() {
            listener(msg);
        }
    }

    /// 取出并清空待报告的落盘失败。
    pub fn take_save_error(&self) -> Option<String> {
        self.save_error.lock().unwrap().take()
    }

    pub(crate) fn remember_session_key(&self, cat_id: &str, key: crypto::SessionKey) {
        self.session_keys
            .lock()
            .unwrap()
            .insert(cat_id.to_string(), key);
    }

    pub(crate) fn session_key(&self, cat_id: &str) -> Option<crypto::SessionKey> {
        self.session_keys.lock().unwrap().get(cat_id).cloned()
    }

    pub(crate) fn forget_session_key(&self, cat_id: &str) {
        self.session_keys.lock().unwrap().remove(cat_id);
    }

    fn forget_all_session_keys(&self) {
        self.session_keys.lock().unwrap().clear();
    }

    pub(crate) fn check_unlock_allowed(&self) -> Result<(), String> {
        let gate = self.unlock_gate.lock().unwrap();
        match cooldown_remaining(gate.fails, gate.last_fail, Instant::now()) {
            Some(left) => Err(format!(
                "PIN 连续输错 {} 次，请 {} 秒后再试",
                gate.fails,
                left.as_secs() + 1
            )),
            None => Ok(()),
        }
    }

    pub(crate) fn note_unlock_failure(&self) {
        let mut gate = self.unlock_gate.lock().unwrap();
        gate.fails = gate.fails.saturating_add(1);
        gate.last_fail = Some(Instant::now());
    }

    pub(crate) fn note_unlock_success(&self) {
        *self.unlock_gate.lock().unwrap() = UnlockGate::default();
    }

    pub fn snapshot_for_undo(&self) {
        *self.undo_mark.lock().unwrap() = None;
        self.push_undo_snapshot();
    }

    fn snapshot_for_undo_coalesced(&self, tag: &str) {
        let now = Instant::now();
        let mut mark = self.undo_mark.lock().unwrap();
        if coalesces_into_previous(
            mark.as_ref(),
            tag,
            now,
            UNDO_COALESCE_WINDOW,
            UNDO_COALESCE_MAX_RUN,
        ) {
            if let Some(mark) = mark.as_mut() {
                mark.last = now;
            }
            return;
        }
        *mark = Some(UndoMark {
            tag: tag.to_string(),
            last: now,
            run_started: now,
        });
        drop(mark);
        self.push_undo_snapshot();
    }

    fn push_undo_snapshot(&self) {
        let current = self.state.lock().unwrap().sanitized_for_disk();
        let mut stack = self.undo_stack.lock().unwrap();
        if stack.len() >= 30 {
            stack.pop_front();
        }
        stack.push_back(current);
    }

    pub fn pop_undo(&self) -> Option<AppState> {
        *self.undo_mark.lock().unwrap() = None;
        let mut stack = self.undo_stack.lock().unwrap();
        stack.pop_back()
    }

    fn snapshot(&self) -> AppState {
        self.state.lock().unwrap().for_ipc()
    }
}

#[derive(Debug, Serialize)]
pub struct InitPayload {
    pub state: AppState,
    pub palettes: Vec<crate::models::PaletteDef>,
    pub now_iso: String,
    pub warning: Option<String>,
}

#[tauri::command]
pub fn get_initial_data(app_state: State<'_, AppStateWrapper>) -> InitPayload {
    let state = app_state.snapshot();
    InitPayload {
        state,
        palettes: PALETTES.to_vec(),
        now_iso: datetime::to_iso(Local::now().naive_local()),
        warning: app_state
            .load_warning
            .lock()
            .unwrap()
            .take()
            .or_else(|| app_state.take_save_error()),
    }
}

#[tauri::command]
pub fn take_save_error(app_state: State<'_, AppStateWrapper>) -> Option<String> {
    app_state.take_save_error()
}

fn mutate_and_save<F, R>(app_state: &State<'_, AppStateWrapper>, f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    app_state.snapshot_for_undo();
    let result = {
        let mut guard = app_state.state.lock().unwrap();
        f(&mut guard)
    };
    app_state.schedule_persist();
    result
}

/// 仅修改并落盘，不压入撤销栈（纯视图状态开关使用）。
fn mutate_only_save<F, R>(app_state: &State<'_, AppStateWrapper>, f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    let result = {
        let mut guard = app_state.state.lock().unwrap();
        f(&mut guard)
    };
    app_state.schedule_persist();
    result
}

fn mutate_and_save_coalesced<F, R>(app_state: &State<'_, AppStateWrapper>, tag: &str, f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    app_state.snapshot_for_undo_coalesced(tag);
    let result = {
        let mut guard = app_state.state.lock().unwrap();
        f(&mut guard)
    };
    app_state.schedule_persist();
    result
}

#[tauri::command(async)]
pub fn set_active_category(index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    let wire = {
        let mut guard = app_state.state.lock().unwrap();
        let old_idx = guard.active_index;
        guard.active_index = index;
        guard.clamp_active();
        if old_idx != guard.active_index {
            for cat in &mut guard.categories {
                if cat.cat_type == CategoryType::Secret {
                    cat.lock();
                }
            }
            app_state.forget_all_session_keys();
        }
        guard.for_ipc()
    };
    app_state.schedule_persist();
    wire
}

#[tauri::command(async)]
pub fn next_theme(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.theme_index = (cat.theme_index + 1) % PALETTES.len();
        }
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn set_theme(theme_index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.theme_index = theme_index % PALETTES.len();
        }
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn set_category_theme(
    index: usize,
    theme_index: usize,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        if let Some(cat) = state.categories.get_mut(index) {
            cat.theme_index = theme_index % PALETTES.len();
        }
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_pin(window: WebviewWindow, app_state: State<'_, AppStateWrapper>) -> bool {
    let is_pinned = {
        let mut guard = app_state.state.lock().unwrap();
        guard.is_pinned = !guard.is_pinned;
        guard.is_pinned
    };
    app_state.schedule_persist();

    if let Err(err) = window.set_always_on_top(is_pinned) {
        eprintln!("Failed to set_always_on_top({is_pinned}): {err}");
    }
    is_pinned
}

#[tauri::command(async)]
pub fn add_todo(text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let now = Local::now().naive_local();
    mutate_and_save(&app_state, |state| {
        actions::add_todo(state, &text, now);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_todo(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_todo(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn delete_todo(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_todo(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn update_todo_text(
    id: String,
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::set_text(state, &id, &text);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn set_todo_due(
    id: String,
    due: Option<String>,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    let parsed_due = due.as_deref().and_then(datetime::parse_flexible);
    mutate_and_save(&app_state, |state| {
        actions::set_due(state, &id, parsed_due);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_todo_pin(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_pinned(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn move_todo(id: String, delta: i32, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_todo(state, &id, delta);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn reorder_todo(
    from_id: String,
    to_id: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::reorder_todo(state, &from_id, &to_id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn move_todo_to_category(
    todo_id: String,
    target_cat_id: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_todo_to_category(state, &todo_id, &target_cat_id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn clear_completed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::clear_completed(state);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_completed_collapsed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_only_save(&app_state, |state| {
        actions::toggle_completed_section(state);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_subtasks_collapsed(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_only_save(&app_state, |state| {
        actions::toggle_subtasks_collapsed(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn add_subtask(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::add_subtask(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_subtask(
    id: String,
    subtask_id: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_subtask(state, &id, &subtask_id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn delete_subtask(
    id: String,
    subtask_id: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_subtask(state, &id, &subtask_id);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn update_subtask_text(
    id: String,
    subtask_id: String,
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::set_subtask_text(state, &id, &subtask_id, &text);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn create_category(kind: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let cat_type = CategoryType::from_key(&kind);
    mutate_and_save(&app_state, |state| {
        actions::create_category(state, cat_type);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn delete_category(index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_category(state, index);
    });
    app_state.forget_all_session_keys();
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_timeline_tab(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_timeline_visibility(state);
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn toggle_secret_tab(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_secret_visibility(state);
    });
    app_state.forget_all_session_keys();
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn rename_category(
    index: usize,
    name: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save(&app_state, |state| {
        if let Some(cat) = state.categories.get_mut(index) {
            let t = name.trim();
            if !t.is_empty() {
                cat.name = t.to_string();
            }
        }
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn move_category(index: usize, delta: i32, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_category(state, index, delta);
    });
    app_state.snapshot()
}

fn write_memo_text(state: &mut AppState, cat_id: &str, text: String) -> bool {
    match state.categories.iter_mut().find(|c| c.id == cat_id) {
        Some(cat) if cat.cat_type == CategoryType::Normal => {
            cat.memo_text = text;
            true
        }
        _ => false,
    }
}

#[tauri::command(async)]
pub fn update_memo(
    cat_id: String,
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    mutate_and_save_coalesced(&app_state, &format!("memo:{cat_id}"), |state| {
        write_memo_text(state, &cat_id, text);
    });
    app_state.snapshot()
}

#[derive(Debug, Serialize)]
pub struct TimelineRow {
    pub id: String,
    pub cat_id: String,
    pub cat_name: String,
    pub text: String,
    pub due_at: Option<String>,
    pub due_label: String,
    pub completed: bool,
    pub is_overdue: bool,
}

#[derive(Debug, Serialize)]
pub struct TimelineGroup {
    pub id: String,
    pub title: String,
    pub rows: Vec<TimelineRow>,
}

fn assemble_groups(
    items: Vec<(datetime::Bucket, TimelineRow)>,
    now: chrono::NaiveDateTime,
) -> Vec<TimelineGroup> {
    let mut groups: Vec<TimelineGroup> = Vec::new();
    for (bucket, row) in items {
        let key = bucket.key();
        match groups.iter_mut().find(|g| g.id == key) {
            Some(group) => group.rows.push(row),
            None => groups.push(TimelineGroup {
                id: key.to_string(),
                title: bucket.label(now),
                rows: vec![row],
            }),
        }
    }
    groups
}

#[tauri::command]
pub fn get_timeline_groups(app_state: State<'_, AppStateWrapper>) -> Vec<TimelineGroup> {
    let guard = app_state.state.lock().unwrap();
    let now = Local::now().naive_local();

    let (scope, period) = match guard.categories.get(guard.active_index) {
        Some(cat) => (
            cat.timeline_scope.clone(),
            datetime::Period::from_key(&cat.timeline_period),
        ),
        None => ("all".to_string(), datetime::Period::All),
    };

    let items = actions::timeline_entries(&guard, now, &scope, period)
        .into_iter()
        .map(|entry| {
            let cat = &guard.categories[entry.cat];
            let item = &cat.todo_items[entry.item];
            let row = TimelineRow {
                id: item.id.clone(),
                cat_id: cat.id.clone(),
                cat_name: cat.name.clone(),
                text: item.text.clone(),
                due_at: item.due_at.map(datetime::to_iso),
                due_label: item
                    .due_at
                    .map(|d| datetime::format_smart(d, now))
                    .unwrap_or_else(|| "未设时间".to_string()),
                completed: item.completed,
                is_overdue: !item.completed && item.due_at.is_some_and(|d| d < now),
            };
            (entry.bucket, row)
        })
        .collect();

    assemble_groups(items, now)
}

#[tauri::command(async)]
pub fn set_timeline_scope(scope: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_only_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.timeline_scope = scope;
        }
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn set_timeline_period(period: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_only_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.timeline_period = period;
        }
    });
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn add_timeline_item(
    cat_id: String,
    text: String,
    due: Option<String>,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    let parsed_due = due.as_deref().and_then(datetime::parse_flexible);
    mutate_and_save(&app_state, |state| {
        actions::add_timeline_item(state, &cat_id, &text, parsed_due);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn get_timeline_presets() -> Vec<Preset> {
    datetime::presets(Local::now().naive_local())
}

#[tauri::command]
pub fn get_picker_presets() -> Vec<Preset> {
    datetime::picker_presets(Local::now().naive_local())
}

#[tauri::command]
pub fn get_month_grid(year: i32, month: u32) -> Vec<DayCell> {
    datetime::month_grid(year, month, Local::now().naive_local())
}

#[tauri::command(async)]
pub fn export_backup(
    include_secrets: bool,
    app_state: State<'_, AppStateWrapper>,
) -> Result<String, String> {
    let snapshot = app_state.state.lock().unwrap().sanitized_for_disk();
    storage::export_backup(&snapshot, Local::now().naive_local(), include_secrets)
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn import_backup(
    content: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<AppState, String> {
    let state = storage::import_backup(&content, Local::now().naive_local())?;
    app_state.snapshot_for_undo();
    app_state.forget_all_session_keys();
    let wire = {
        let mut guard = app_state.state.lock().unwrap();
        *guard = state;
        guard.for_ipc()
    };
    app_state.schedule_persist();
    Ok(wire)
}

#[tauri::command(async)]
pub fn reset_to_seed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |s| {
        *s = storage::get_seed_state(Local::now().naive_local());
    });
    app_state.forget_all_session_keys();
    app_state.snapshot()
}

#[tauri::command(async)]
pub fn undo(app_state: State<'_, AppStateWrapper>) -> Result<AppState, String> {
    if let Some(prev) = app_state.pop_undo() {
        app_state.forget_all_session_keys();
        let wire = {
            let mut guard = app_state.state.lock().unwrap();
            *guard = prev;
            guard.for_ipc()
        };
        app_state.schedule_persist();
        Ok(wire)
    } else {
        Err("没有可撤销的动作".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Category;

    #[test]
    fn repeated_wrong_pins_start_costing_time() {
        assert_eq!(unlock_cooldown(0), Duration::ZERO);
        assert_eq!(unlock_cooldown(FREE_UNLOCK_ATTEMPTS - 1), Duration::ZERO);
        const { assert!(FREE_UNLOCK_ATTEMPTS >= 5) };
        assert_eq!(
            unlock_cooldown(FREE_UNLOCK_ATTEMPTS),
            Duration::from_secs(1)
        );
        assert_eq!(
            unlock_cooldown(FREE_UNLOCK_ATTEMPTS + 3),
            Duration::from_secs(8)
        );
        let capped = unlock_cooldown(FREE_UNLOCK_ATTEMPTS + 5);
        assert_eq!(capped, Duration::from_secs(32));
        assert_eq!(unlock_cooldown(9999), capped);
    }

    #[test]
    fn the_cooldown_lets_you_try_again_once_it_elapses() {
        let base = Instant::now();
        assert_eq!(cooldown_remaining(1, Some(base), base), None);
        let left = cooldown_remaining(FREE_UNLOCK_ATTEMPTS, Some(base), base).unwrap();
        assert_eq!(left, Duration::from_secs(1));
        assert_eq!(
            cooldown_remaining(
                FREE_UNLOCK_ATTEMPTS,
                Some(base),
                base + Duration::from_secs(1)
            ),
            None
        );
        assert_eq!(cooldown_remaining(FREE_UNLOCK_ATTEMPTS, None, base), None);
    }

    #[test]
    fn a_failed_save_is_recorded_instead_of_being_dropped() {
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        assert!(wrapper.take_save_error().is_none());
        wrapper.report_save_error("写入失败：磁盘空间不足");
        assert_eq!(
            wrapper.take_save_error().as_deref(),
            Some("写入失败：磁盘空间不足")
        );
        assert!(wrapper.take_save_error().is_none());
    }

    #[test]
    fn a_save_failure_without_an_app_handle_still_leaves_a_record() {
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        wrapper.report_save_error("写入失败：权限不足");
        assert_eq!(
            wrapper.take_save_error().as_deref(),
            Some("写入失败：权限不足")
        );
    }

    #[test]
    fn the_latest_save_failure_wins() {
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        wrapper.report_save_error("第一次失败");
        wrapper.report_save_error("第二次失败");
        assert_eq!(wrapper.take_save_error().as_deref(), Some("第二次失败"));
    }

    fn state_with(kinds: &[CategoryType]) -> AppState {
        let mut state = AppState::default();
        for k in kinds {
            state
                .categories
                .push(Category::new(*k, k.default_name(), 0));
        }
        state
    }

    #[test]
    fn a_normal_category_accepts_memo_text() {
        let mut state = state_with(&[CategoryType::Normal]);
        let id = state.categories[0].id.clone();
        assert!(write_memo_text(&mut state, &id, "购物清单".to_string()));
        assert_eq!(state.categories[0].memo_text, "购物清单");
    }

    #[test]
    fn a_secret_category_never_accepts_plaintext_in_memo_text() {
        let mut state = state_with(&[CategoryType::Normal, CategoryType::Secret]);
        state.active_index = 1;
        let secret_id = state.categories[1].id.clone();
        assert!(!write_memo_text(
            &mut state,
            &secret_id,
            "银行卡密码".to_string()
        ));
        assert!(state.categories[1].memo_text.is_empty());
    }

    #[test]
    fn todo_and_timeline_categories_are_refused_too() {
        for kind in [CategoryType::Todo, CategoryType::Timeline] {
            let mut state = state_with(&[kind]);
            let id = state.categories[0].id.clone();
            assert!(!write_memo_text(&mut state, &id, "走失的正文".to_string()));
            assert!(state.categories[0].memo_text.is_empty());
        }
    }

    #[test]
    fn writing_with_no_categories_at_all_is_a_no_op() {
        let mut state = AppState::default();
        assert!(!write_memo_text(&mut state, "any", "无处可去".to_string()));
    }

    #[test]
    fn a_late_write_lands_on_its_own_category_not_the_visible_one() {
        let mut state = state_with(&[CategoryType::Normal, CategoryType::Normal]);
        let first = state.categories[0].id.clone();
        state.active_index = 1;
        assert!(write_memo_text(
            &mut state,
            &first,
            "迟到的正文".to_string()
        ));
        assert_eq!(state.categories[0].memo_text, "迟到的正文");
        assert!(state.categories[1].memo_text.is_empty());
    }

    #[test]
    fn a_write_for_a_category_that_is_already_gone_is_dropped() {
        let mut state = state_with(&[CategoryType::Normal]);
        assert!(!write_memo_text(
            &mut state,
            "已经删掉的 id",
            "无主的正文".to_string()
        ));
        assert!(state.categories[0].memo_text.is_empty());
    }

    fn mark(tag: &str, last: Instant, run_started: Instant) -> UndoMark {
        UndoMark {
            tag: tag.to_string(),
            last,
            run_started,
        }
    }

    #[test]
    fn typing_without_pausing_stays_one_undo_step() {
        let t0 = Instant::now();
        let m = mark("memo:a", t0, t0);
        assert!(coalesces_into_previous(
            Some(&m),
            "memo:a",
            t0 + Duration::from_millis(400),
            UNDO_COALESCE_WINDOW,
            UNDO_COALESCE_MAX_RUN,
        ));
    }

    #[test]
    fn a_pause_starts_a_new_undo_step() {
        let t0 = Instant::now();
        let m = mark("memo:a", t0, t0);
        assert!(!coalesces_into_previous(
            Some(&m),
            "memo:a",
            t0 + UNDO_COALESCE_WINDOW + Duration::from_millis(1),
            UNDO_COALESCE_WINDOW,
            UNDO_COALESCE_MAX_RUN,
        ));
    }

    #[test]
    fn switching_object_starts_a_new_undo_step() {
        let t0 = Instant::now();
        let m = mark("memo:a", t0, t0);
        assert!(!coalesces_into_previous(
            Some(&m),
            "memo:b",
            t0 + Duration::from_millis(50),
            UNDO_COALESCE_WINDOW,
            UNDO_COALESCE_MAX_RUN,
        ));
    }

    #[test]
    fn a_long_run_of_typing_is_eventually_cut_into_another_step() {
        let t0 = Instant::now();
        let m = mark("memo:a", t0 + Duration::from_secs(19), t0);
        assert!(!coalesces_into_previous(
            Some(&m),
            "memo:a",
            t0 + UNDO_COALESCE_MAX_RUN,
            UNDO_COALESCE_WINDOW,
            UNDO_COALESCE_MAX_RUN,
        ));
    }

    #[test]
    fn the_first_keystroke_of_all_always_pushes_a_snapshot() {
        assert!(!coalesces_into_previous(
            None,
            "memo:a",
            Instant::now(),
            UNDO_COALESCE_WINDOW,
            UNDO_COALESCE_MAX_RUN,
        ));
    }

    fn at(y: i32, m: u32, d: u32) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap()
    }

    fn row(id: &str, completed: bool) -> TimelineRow {
        TimelineRow {
            id: id.to_string(),
            cat_id: "cat".to_string(),
            cat_name: "工作".to_string(),
            text: id.to_string(),
            due_at: None,
            due_label: "未设时间".to_string(),
            completed,
            is_overdue: false,
        }
    }

    #[test]
    fn one_bucket_yields_one_group_even_when_it_appears_in_two_runs() {
        use datetime::Bucket;
        let groups = assemble_groups(
            vec![
                (Bucket::Today, row("未完成甲", false)),
                (Bucket::Tomorrow, row("未完成乙", false)),
                (Bucket::Today, row("已完成丙", true)),
            ],
            at(2026, 8, 22),
        );
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].id, "today");
        assert_eq!(groups[0].rows.len(), 2);
        assert_eq!(groups[1].id, "tomorrow");
    }

    #[test]
    fn groups_keep_the_order_they_first_appear_in() {
        use datetime::Bucket;
        let groups = assemble_groups(
            vec![
                (Bucket::Overdue, row("甲", false)),
                (Bucket::Later, row("乙", false)),
                (Bucket::Today, row("丙", false)),
            ],
            at(2026, 8, 22),
        );
        let ids: Vec<&str> = groups.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, vec!["overdue", "later", "today"]);
    }

    #[test]
    fn an_empty_timeline_yields_no_groups() {
        assert!(assemble_groups(vec![], at(2026, 8, 22)).is_empty());
    }

    #[test]
    fn group_titles_come_from_the_backend_bucket_labels() {
        use datetime::Bucket;
        let groups = assemble_groups(vec![(Bucket::Today, row("甲", false))], at(2026, 8, 22));
        assert_eq!(groups[0].title, "今日待办 (8月22日)");
    }

    #[test]
    fn forgetting_a_session_key_removes_the_cached_secret_material() {
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        let (_, key) = crypto::seal_and_keep("hunter2!", "机密正文").unwrap();
        wrapper.remember_session_key("secret-cat", key);
        assert!(wrapper.session_key("secret-cat").is_some());
        wrapper.forget_session_key("secret-cat");
        assert!(wrapper.session_key("secret-cat").is_none());
    }

    #[test]
    fn save_error_listener_is_notified_immediately() {
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        let captured = Arc::new(Mutex::new(Vec::<String>::new()));
        let captured_clone = Arc::clone(&captured);
        wrapper.set_save_error_listener(move |msg| {
            captured_clone.lock().unwrap().push(msg.to_string());
        });

        wrapper.report_save_error("写入失败：磁盘已满");
        assert_eq!(
            *captured.lock().unwrap(),
            vec!["写入失败：磁盘已满".to_string()]
        );
        assert_eq!(
            wrapper.take_save_error().as_deref(),
            Some("写入失败：磁盘已满")
        );
    }

    #[test]
    fn undo_stack_evicts_oldest_entries_beyond_cap() {
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        for i in 0..35 {
            wrapper.state.lock().unwrap().active_index = i;
            wrapper.snapshot_for_undo();
        }
        assert_eq!(wrapper.undo_stack.lock().unwrap().len(), 30);
        assert_eq!(wrapper.pop_undo().unwrap().active_index, 34);
        let mut oldest = 34;
        while let Some(s) = wrapper.pop_undo() {
            oldest = s.active_index;
        }
        assert_eq!(oldest, 5);
    }
}
