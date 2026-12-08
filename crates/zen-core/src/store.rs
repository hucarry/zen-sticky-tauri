use crate::actions;
use crate::crypto;
use crate::datetime;
use crate::models::{AppState, CategoryType, Geometry, PALETTES};
use crate::storage;
use crate::timeline::{self, TimelineGroup};
use chrono::Local;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

/// 进程内唯一的状态管理核心，负责持久化、撤销栈、防抖合并、会话密钥和冷却门。
/// 不包含任何 GUI/框架依赖，可直接在 UI 线程同步读写（KDF 除外，KDF 经 `secret.rs` 拆到 worker 线程）。
pub struct Store {
    pub(crate) state: Arc<Mutex<AppState>>,
    pub(crate) undo_stack: Mutex<VecDeque<AppState>>,
    pub(crate) load_warning: Mutex<Option<String>>,
    save_error: Arc<Mutex<Option<String>>>,
    on_save_error: Arc<Mutex<Option<SaveErrorListener>>>,
    persist_lock: Arc<Mutex<()>>,
    persist_signal: Arc<(Mutex<PersistSignal>, Condvar)>,
    persist_worker: Mutex<Option<JoinHandle<()>>>,
    session_keys: Mutex<HashMap<String, crypto::SessionKey>>,
    unlock_gate: Mutex<UnlockGate>,
    undo_mark: Mutex<Option<UndoMark>>,
}

impl Drop for Store {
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

impl Store {
    pub fn new(initial: AppState, load_warning: Option<String>) -> Self {
        Store {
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

    /// 从默认磁盘路径加载并初始化 Store。
    pub fn load_default() -> Self {
        let outcome = storage::load_app_state(Local::now().naive_local());
        Self::new(outcome.state, outcome.warning)
    }

    pub fn set_save_error_listener<F>(&self, listener: F)
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        *self.on_save_error.lock().unwrap() = Some(Box::new(listener));
    }

    /// 只读访问当前状态（不暴露锁给外部）。
    pub fn read<R>(&self, f: impl FnOnce(&AppState) -> R) -> R {
        let guard = self.state.lock().unwrap();
        f(&guard)
    }

    /// 取走启动期的数据恢复告警（只返回一次）。
    pub fn take_load_warning(&self) -> Option<String> {
        self.load_warning
            .lock()
            .unwrap()
            .take()
            .or_else(|| self.take_save_error())
    }

    /// 取出并清空待报告的落盘失败。
    pub fn take_save_error(&self) -> Option<String> {
        self.save_error.lock().unwrap().take()
    }

    /// 获取脱敏快照（同原 `for_ipc()`，不含密文信封与明文）。
    pub fn ipc_snapshot(&self) -> AppState {
        self.state.lock().unwrap().for_ipc()
    }

    /// 安排一次后台合并落盘（150ms 内多次改动合并为一次写盘）。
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

    /// 立刻同步持久化当前最新状态（退出应用时调用）。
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

    #[cfg(test)]
    pub(crate) fn report_save_error(&self, msg: &str) {
        eprintln!("保存失败：{msg}");
        *self.save_error.lock().unwrap() = Some(msg.to_string());
        if let Some(listener) = self.on_save_error.lock().unwrap().as_ref() {
            listener(msg);
        }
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

    pub(crate) fn forget_all_session_keys(&self) {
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

    fn mutate_and_save<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut AppState) -> R,
    {
        self.snapshot_for_undo();
        let result = {
            let mut guard = self.state.lock().unwrap();
            f(&mut guard)
        };
        self.schedule_persist();
        result
    }

    fn mutate_only_save<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut AppState) -> R,
    {
        let result = {
            let mut guard = self.state.lock().unwrap();
            f(&mut guard)
        };
        self.schedule_persist();
        result
    }

    fn mutate_and_save_coalesced<F, R>(&self, tag: &str, f: F) -> R
    where
        F: FnOnce(&mut AppState) -> R,
    {
        self.snapshot_for_undo_coalesced(tag);
        let result = {
            let mut guard = self.state.lock().unwrap();
            f(&mut guard)
        };
        self.schedule_persist();
        result
    }

    // —— 业务写操作 ——

    /// 切换当前活跃分类；若离开私密分类则立即在内存中上锁并销毁会话密钥。
    pub fn set_active(&self, index: usize) {
        {
            let mut guard = self.state.lock().unwrap();
            let old_idx = guard.active_index;
            guard.active_index = index;
            guard.clamp_active();
            if old_idx != guard.active_index {
                for cat in &mut guard.categories {
                    if cat.cat_type == CategoryType::Secret {
                        cat.lock();
                    }
                }
                self.forget_all_session_keys();
            }
        }
        self.schedule_persist();
    }

    pub fn next_theme(&self) {
        self.mutate_and_save(|state| {
            let idx = state.active_index;
            if let Some(cat) = state.categories.get_mut(idx) {
                cat.theme_index = (cat.theme_index + 1) % PALETTES.len();
            }
        });
    }

    pub fn set_theme(&self, theme_index: usize) {
        self.mutate_and_save(|state| {
            let idx = state.active_index;
            if let Some(cat) = state.categories.get_mut(idx) {
                cat.theme_index = theme_index % PALETTES.len();
            }
        });
    }

    pub fn set_category_theme(&self, index: usize, theme_index: usize) {
        self.mutate_and_save(|state| {
            if let Some(cat) = state.categories.get_mut(index) {
                cat.theme_index = theme_index % PALETTES.len();
            }
        });
    }

    pub fn toggle_window_pinned(&self) -> bool {
        self.mutate_only_save(|state| {
            state.is_pinned = !state.is_pinned;
            state.is_pinned
        })
    }

    pub fn set_auto_hide(&self, enabled: bool) {
        self.mutate_only_save(|state| {
            state.settings.auto_hide_enabled = enabled;
        });
    }

    pub fn set_window_geometry(&self, geom: Geometry) {
        self.mutate_only_save(|state| {
            state.window_geometry = Some(geom);
        });
    }

    pub fn add_todo(&self, text: &str) -> Option<String> {
        let now = Local::now().naive_local();
        self.mutate_and_save(|state| actions::add_todo(state, text, now))
    }

    pub fn toggle_todo(&self, id: &str) -> bool {
        self.mutate_and_save(|state| actions::toggle_todo(state, id))
    }

    pub fn delete_todo(&self, id: &str) -> bool {
        self.mutate_and_save(|state| actions::delete_todo(state, id).is_some())
    }

    pub fn update_todo_text(&self, id: &str, text: &str) -> bool {
        self.mutate_and_save(|state| actions::set_text(state, id, text))
    }

    pub fn set_todo_due(&self, id: &str, due: Option<&str>) -> bool {
        let parsed = due.and_then(datetime::parse_flexible);
        self.mutate_and_save(|state| actions::set_due(state, id, parsed))
    }

    pub fn toggle_todo_pin(&self, id: &str) -> bool {
        self.mutate_and_save(|state| actions::toggle_pinned(state, id))
    }

    pub fn move_todo(&self, id: &str, delta: i32) -> bool {
        self.mutate_and_save(|state| actions::move_todo(state, id, delta))
    }

    pub fn reorder_todo(&self, from_id: &str, to_id: &str) -> bool {
        self.mutate_and_save(|state| actions::reorder_todo(state, from_id, to_id))
    }

    pub fn move_todo_to_category(&self, todo_id: &str, target_cat_id: &str) -> bool {
        self.mutate_and_save(|state| actions::move_todo_to_category(state, todo_id, target_cat_id))
    }

    pub fn clear_completed(&self) -> usize {
        self.mutate_and_save(actions::clear_completed)
    }

    pub fn toggle_completed_collapsed(&self) -> bool {
        self.mutate_only_save(actions::toggle_completed_section)
    }

    pub fn toggle_subtasks_collapsed(&self, id: &str) -> bool {
        self.mutate_only_save(|state| actions::toggle_subtasks_collapsed(state, id))
    }

    pub fn add_subtask(&self, id: &str) -> Option<String> {
        self.mutate_and_save(|state| actions::add_subtask(state, id))
    }

    pub fn toggle_subtask(&self, id: &str, subtask_id: &str) -> bool {
        self.mutate_and_save(|state| actions::toggle_subtask(state, id, subtask_id))
    }

    pub fn delete_subtask(&self, id: &str, subtask_id: &str) -> bool {
        self.mutate_and_save(|state| actions::delete_subtask(state, id, subtask_id))
    }

    pub fn update_subtask_text(&self, id: &str, subtask_id: &str, text: &str) -> bool {
        self.mutate_and_save(|state| actions::set_subtask_text(state, id, subtask_id, text))
    }

    pub fn create_category(&self, kind: CategoryType) -> Option<usize> {
        self.mutate_and_save(|state| actions::create_category(state, kind))
    }

    pub fn delete_category(&self, index: usize) -> bool {
        let removed =
            self.mutate_and_save(|state| actions::delete_category(state, index).is_some());
        if removed {
            self.forget_all_session_keys();
        }
        removed
    }

    pub fn toggle_timeline_tab(&self) -> bool {
        self.mutate_and_save(actions::toggle_timeline_visibility)
    }

    pub fn toggle_secret_tab(&self) -> bool {
        let changed = self.mutate_and_save(actions::toggle_secret_visibility);
        self.forget_all_session_keys();
        changed
    }

    pub fn rename_category(&self, index: usize, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.mutate_and_save(|state| {
            if let Some(cat) = state.categories.get_mut(index) {
                cat.name = trimmed.to_string();
                true
            } else {
                false
            }
        })
    }

    pub fn move_category(&self, index: usize, delta: i32) -> Option<usize> {
        self.mutate_and_save(|state| actions::move_category(state, index, delta))
    }

    pub fn update_memo(&self, cat_id: &str, text: String) -> bool {
        self.mutate_and_save_coalesced(&format!("memo:{cat_id}"), |state| {
            write_memo_text(state, cat_id, text)
        })
    }

    pub fn set_timeline_scope(&self, scope: String) {
        self.mutate_only_save(|state| {
            let idx = state.active_index;
            if let Some(cat) = state.categories.get_mut(idx) {
                cat.timeline_scope = scope;
            }
        });
    }

    pub fn set_timeline_period(&self, period: String) {
        self.mutate_only_save(|state| {
            let idx = state.active_index;
            if let Some(cat) = state.categories.get_mut(idx) {
                cat.timeline_period = period;
            }
        });
    }

    pub fn add_timeline_item(&self, cat_id: &str, text: &str, due: Option<&str>) -> Option<String> {
        let parsed = due.and_then(datetime::parse_flexible);
        self.mutate_and_save(|state| actions::add_timeline_item(state, cat_id, text, parsed))
    }

    pub fn timeline_groups(&self, now: chrono::NaiveDateTime) -> Vec<TimelineGroup> {
        let guard = self.state.lock().unwrap();
        timeline::build_timeline_groups(&guard, now)
    }

    pub fn export_backup(&self, include_secrets: bool) -> Result<String, String> {
        let snapshot = self.state.lock().unwrap().sanitized_for_disk();
        storage::export_backup(&snapshot, Local::now().naive_local(), include_secrets)
            .map_err(|e| e.to_string())
    }

    pub fn import_backup(&self, content: &str) -> Result<(), String> {
        let imported = storage::import_backup(content, Local::now().naive_local())?;
        self.snapshot_for_undo();
        self.forget_all_session_keys();
        {
            let mut guard = self.state.lock().unwrap();
            *guard = imported;
        }
        self.schedule_persist();
        Ok(())
    }

    pub fn reset_to_seed(&self) {
        self.mutate_and_save(|s| {
            *s = storage::get_seed_state(Local::now().naive_local());
        });
        self.forget_all_session_keys();
    }

    pub fn undo(&self) -> Result<(), String> {
        if let Some(prev) = self.pop_undo() {
            self.forget_all_session_keys();
            {
                let mut guard = self.state.lock().unwrap();
                *guard = prev;
            }
            self.schedule_persist();
            Ok(())
        } else {
            Err("没有可撤销的动作".to_string())
        }
    }
}

pub(crate) fn write_memo_text(state: &mut AppState, cat_id: &str, text: String) -> bool {
    match state.categories.iter_mut().find(|c| c.id == cat_id) {
        Some(cat) if cat.cat_type == CategoryType::Normal => {
            cat.memo_text = text;
            true
        }
        _ => false,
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
        let store = Store::new(AppState::default(), None);
        assert!(store.take_save_error().is_none());
        store.report_save_error("写入失败：磁盘空间不足");
        assert_eq!(
            store.take_save_error().as_deref(),
            Some("写入失败：磁盘空间不足")
        );
        assert!(store.take_save_error().is_none());
    }

    #[test]
    fn the_latest_save_failure_wins() {
        let store = Store::new(AppState::default(), None);
        store.report_save_error("第一次失败");
        store.report_save_error("第二次失败");
        assert_eq!(store.take_save_error().as_deref(), Some("第二次失败"));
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

    #[test]
    fn forgetting_a_session_key_removes_the_cached_secret_material() {
        let store = Store::new(AppState::default(), None);
        let (_, key) = crypto::seal_and_keep("hunter2!", "机密正文").unwrap();
        store.remember_session_key("secret-cat", key);
        assert!(store.session_key("secret-cat").is_some());
        store.forget_session_key("secret-cat");
        assert!(store.session_key("secret-cat").is_none());
    }

    #[test]
    fn save_error_listener_is_notified_immediately() {
        let store = Store::new(AppState::default(), None);
        let captured = Arc::new(Mutex::new(Vec::<String>::new()));
        let captured_clone = Arc::clone(&captured);
        store.set_save_error_listener(move |msg| {
            captured_clone.lock().unwrap().push(msg.to_string());
        });

        store.report_save_error("写入失败：磁盘已满");
        assert_eq!(
            *captured.lock().unwrap(),
            vec!["写入失败：磁盘已满".to_string()]
        );
        assert_eq!(
            store.take_save_error().as_deref(),
            Some("写入失败：磁盘已满")
        );
    }

    #[test]
    fn undo_stack_evicts_oldest_entries_beyond_cap() {
        let store = Store::new(AppState::default(), None);
        for i in 0..35 {
            store.state.lock().unwrap().active_index = i;
            store.snapshot_for_undo();
        }
        assert_eq!(store.undo_stack.lock().unwrap().len(), 30);
        assert_eq!(store.pop_undo().unwrap().active_index, 34);
        let mut oldest = 34;
        while let Some(s) = store.pop_undo() {
            oldest = s.active_index;
        }
        assert_eq!(oldest, 5);
    }
}
