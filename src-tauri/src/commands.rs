use crate::actions;
use crate::crypto;
use crate::datetime::{self, DayCell, Preset};
use crate::models::{AppState, CategoryType, PALETTES};
use crate::storage;
use chrono::Local;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Runtime, State, WebviewWindow};

pub struct AppStateWrapper {
    pub state: Mutex<AppState>,
    pub undo_stack: Mutex<Vec<AppState>>,
    /// 加载期的告警（数据损坏已回退 / 已重置为默认）。
    /// 用 take 语义只上报一次；启动时直接 emit 会赶在 webview 就绪之前丢掉。
    pub load_warning: Mutex<Option<String>>,
    /// 最近一次落盘失败。
    ///
    /// 此前所有持久化都写成 `let _ = save_app_state(..)`：磁盘满、文件被占用、
    /// 权限变更全部无声吞掉，内存状态照常返回前端，界面显示保存成功。前面为原子写
    /// 做的 sync_all 与备份轮转再严谨，错误在这一层丢掉就等于没做。
    ///
    /// 用 take 语义：前端在每条命令返回后取走一次（`take_save_error`），没人取走时
    /// 由下一次 `get_initial_data` 补报，所以托盘在 webview 关闭期间的失败也不会丢。
    ///
    /// 不把 `AppHandle` 存进受管状态来主动 emit —— 那会让 `cargo test --lib` 的测试
    /// 二进制在加载时就以 STATUS_ENTRYPOINT_NOT_FOUND 失败（句柄字段把 Wry 运行时的
    /// 导入拖进了测试 exe），等于用一条静默换掉整个测试门。
    save_error: Mutex<Option<String>>,
    /// 本会话已解锁的私密分类的派生密钥，按分类 id 存。
    ///
    /// 只有解锁（或设置 PIN）能往里写。使用前还要过两道关：分类的 `session_pin`
    /// 仍在（任何 `Category::lock()` 都会清掉它），且钥匙的 salt 与当前信封相符。
    /// 所以即使某条上锁路径漏了清理，也不会让一把过期的钥匙参与封装。
    session_keys: Mutex<HashMap<String, crypto::SessionKey>>,
    /// 连续输错 PIN 的冷却门。
    unlock_gate: Mutex<UnlockGate>,
    /// 上一次撤销快照的来源标记，用来把连续打字合并成一步。
    undo_mark: Mutex<Option<UndoMark>>,
}

/// 上一次撤销快照来自哪里、什么时候。
#[derive(Debug)]
struct UndoMark {
    /// 改动来源，带上被改对象的 id：换了对象就该另起一步。
    tag: String,
    /// 这一串合并里最近一次改动的时刻。
    last: Instant,
    /// 这一串合并的起点。
    run_started: Instant,
}

/// 同一标记的连续改动，间隔小于这个值就并进上一步。
const UNDO_COALESCE_WINDOW: Duration = Duration::from_secs(3);

/// 一串合并最多覆盖这么长时间，之后强制另起一步。
const UNDO_COALESCE_MAX_RUN: Duration = Duration::from_secs(20);

/// 这次改动能不能并进上一步撤销里。
///
/// 备忘正文每 400ms 落一次盘，每次都压一份完整快照：打十几秒字就能把 30 格撤销栈填满,
/// 真正想撤的那一步（误删一条待办）早被挤了出去，而一次 Ctrl+Z 只退回 400ms 的输入。
///
/// 合并有两条边界。静默超过 `window` 算新的一步 —— 用户停手了，那个时刻的状态值得留住。
/// 一串合并超过 `max_run` 也强制断开：否则连打五分钟只留一步，一次撤销把五分钟全退掉。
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

/// 连续输错 PIN 的计数与时间点。
#[derive(Debug, Default)]
struct UnlockGate {
    fails: u32,
    last_fail: Option<Instant>,
}

/// 前几次不罚的次数。少按一位、按错一位太常见，第一次就罚等待只会惹人。
///
/// PIN 允许 4 位起（见 `crypto::MIN_PIN_LEN`），于是自动解锁会在用户还没打完时就把
/// 前缀当成完整 PIN 试出去 —— 一个 6 位 PIN 中途犹豫几次，免罚额度就被前缀吃光，
/// 等到打完的那一次反而撞上冷却。放宽到 5 次是给这种情况留出余量：指数递增那段没动，
/// 5 次之后照样 1s → 2s → 4s …，枚举一万种组合仍然要几十小时。
const FREE_UNLOCK_ATTEMPTS: u32 = 5;

/// 连续失败 `fails` 次之后，下一次尝试前应当等待多久。
///
/// 自动解锁在 PIN 达到长度后每次输入变化都会发起一次尝试，每次都是一整轮 Argon2id：
/// 没有冷却时，一串错误输入既能持续占着 CPU，也让「一次次猜」几乎不付代价。指数递增
/// 但要封顶 —— 真忘了 PIN 的用户不该被锁进一个越来越长的等待里。
fn unlock_cooldown(fails: u32) -> Duration {
    if fails < FREE_UNLOCK_ATTEMPTS {
        return Duration::ZERO;
    }
    let steps = (fails - FREE_UNLOCK_ATTEMPTS).min(5);
    Duration::from_secs(1u64 << steps)
}

/// 距离下一次允许尝试还剩多久。`None` = 现在就能试。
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
            state: Mutex::new(initial),
            undo_stack: Mutex::new(Vec::new()),
            load_warning: Mutex::new(load_warning),
            save_error: Mutex::new(None),
            session_keys: Mutex::new(HashMap::new()),
            unlock_gate: Mutex::new(UnlockGate::default()),
            undo_mark: Mutex::new(None),
        }
    }

    /// 持久化当前状态。这是唯一允许调用 save_app_state 的地方。
    pub fn persist(&self, state: &AppState) {
        if let Err(err) = storage::save_app_state(state) {
            self.report_save_error(&format!("{err}"));
        }
    }

    /// 落盘失败的唯一出口：写 stderr 并记进状态，等前端取走。
    fn report_save_error(&self, msg: &str) {
        eprintln!("保存失败：{msg}");
        *self.save_error.lock().unwrap() = Some(msg.to_string());
    }

    /// 取出并清空待报告的落盘失败。
    pub fn take_save_error(&self) -> Option<String> {
        self.save_error.lock().unwrap().take()
    }

    /// 记住某个私密分类本会话的派生密钥。
    fn remember_session_key(&self, cat_id: &str, key: crypto::SessionKey) {
        self.session_keys
            .lock()
            .unwrap()
            .insert(cat_id.to_string(), key);
    }

    /// 取一份会话密钥的副本，离开作用域即清零。
    fn session_key(&self, cat_id: &str) -> Option<crypto::SessionKey> {
        self.session_keys.lock().unwrap().get(cat_id).cloned()
    }

    /// 上锁 / 分类消失时丢掉密钥，别让它在内存里躺到进程结束。
    pub(crate) fn forget_session_key(&self, cat_id: &str) {
        self.session_keys.lock().unwrap().remove(cat_id);
    }

    /// 整体上锁、导入、重置、撤销之后：全部作废。
    fn forget_all_session_keys(&self) {
        self.session_keys.lock().unwrap().clear();
    }

    /// 冷却中则拒绝这次解锁，附上还要等多久。
    fn check_unlock_allowed(&self) -> Result<(), String> {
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

    fn note_unlock_failure(&self) {
        let mut gate = self.unlock_gate.lock().unwrap();
        gate.fails = gate.fails.saturating_add(1);
        gate.last_fail = Some(Instant::now());
    }

    fn note_unlock_success(&self) {
        *self.unlock_gate.lock().unwrap() = UnlockGate::default();
    }

    /// 一步明确操作之前的快照。
    pub fn snapshot_for_undo(&self) {
        // 明确的一步（删除、清空、导入…）自己就是一步，也打断正在合并的那一串输入。
        *self.undo_mark.lock().unwrap() = None;
        self.push_undo_snapshot();
    }

    /// 连续微改动的快照：同一 `tag` 的连续改动在撤销栈里合并成一步。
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
            // 栈里已经有一份「这段输入开始之前」的快照，那才是用户想回到的地方。
            // 只把这一串的最后活动时间往后推，不再压新的。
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
        // 先放掉 mark，再去拿 state / undo_stack，避免同时持有两把锁。
        drop(mark);
        self.push_undo_snapshot();
    }

    fn push_undo_snapshot(&self) {
        // 快照必须先脱敏。此前存的是 AppState 全量 clone，里面带着 session_pin
        // 明文与解锁后的正文，最多 30 份常驻内存，且绕过了 lock() 和
        // sanitized_for_disk() 两条清理路径 —— 锁定私密分类之后，PIN 仍然躺在
        // 撤销栈里。代价是撤销会顺带回到锁定态，这个方向上宁可保守。
        let current = self.state.lock().unwrap().sanitized_for_disk();
        let mut stack = self.undo_stack.lock().unwrap();
        if stack.len() >= 30 {
            stack.remove(0);
        }
        stack.push(current);
    }

    pub fn pop_undo(&self) -> Option<AppState> {
        // 退掉一步之后，合并标记指向的快照已不在栈顶：下一次输入必须另起一步，
        // 否则连按两次撤销会因为"还在合并窗口内"而少压一份快照。
        *self.undo_mark.lock().unwrap() = None;
        let mut stack = self.undo_stack.lock().unwrap();
        stack.pop()
    }

    /// 发往前端的状态快照。所有命令的返回值都必须走这里，别直接 clone() ——
    /// 那会把密文信封一并送进 webview。见 AppState::for_ipc。
    fn snapshot(&self) -> AppState {
        self.state.lock().unwrap().for_ipc()
    }
}

#[derive(Debug, Serialize)]
pub struct InitPayload {
    pub state: AppState,
    pub palettes: Vec<crate::models::PaletteDef>,
    pub now_iso: String,
    /// 加载期告警，仅首次调用返回。数据损坏后静默回退是最不该发生的静默。
    pub warning: Option<String>,
}

#[tauri::command]
pub fn get_initial_data(app_state: State<'_, AppStateWrapper>) -> InitPayload {
    let state = app_state.snapshot();
    InitPayload {
        state,
        palettes: PALETTES.to_vec(),
        now_iso: datetime::to_iso(Local::now().naive_local()),
        // 两条都是"最不该静默"的信息。加载告警优先，其次补报可能被 emit 丢掉的
        // 落盘失败（例如托盘操作在 webview 就绪前失败）。
        warning: app_state
            .load_warning
            .lock()
            .unwrap()
            .take()
            .or_else(|| app_state.take_save_error()),
    }
}

/// 取走并清空待报告的落盘失败。前端在每条命令返回后调一次。
///
/// 命令本身极轻（拿锁 + take 一个 Option），代价是每个用户动作多一次 IPC 往返，
/// 换来的是"改动没落盘"能立刻告诉用户，而不是等到下次启动。
#[tauri::command]
pub fn take_save_error(app_state: State<'_, AppStateWrapper>) -> Option<String> {
    app_state.take_save_error()
}

fn mutate_and_save<F, R>(app_state: &State<'_, AppStateWrapper>, f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    app_state.snapshot_for_undo();
    let mut guard = app_state.state.lock().unwrap();
    let result = f(&mut guard);
    app_state.persist(&guard);
    result
}

/// 同 [`mutate_and_save`]，但连续的同 `tag` 改动在撤销栈里只占一步。
///
/// 给防抖类写入用（备忘正文、待办标题这种一路打字一路落盘的）。`tag` 必须带上被改
/// 对象的 id，否则换一条便签接着打字会被并进上一条的那一步里。
fn mutate_and_save_coalesced<F, R>(app_state: &State<'_, AppStateWrapper>, tag: &str, f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    app_state.snapshot_for_undo_coalesced(tag);
    let mut guard = app_state.state.lock().unwrap();
    let result = f(&mut guard);
    app_state.persist(&guard);
    result
}

#[tauri::command]
pub fn set_active_category(index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    let mut guard = app_state.state.lock().unwrap();
    let old_idx = guard.active_index;
    guard.active_index = index;
    guard.clamp_active();
    // 切换到不同标签时：只要切换离开私密分类，私密便签自动在内存中上锁
    if old_idx != guard.active_index {
        for cat in &mut guard.categories {
            if cat.cat_type == CategoryType::Secret {
                cat.lock();
            }
        }
        // 上锁就意味着这把会话密钥不该再被用来封装任何东西。
        app_state.forget_all_session_keys();
    }
    app_state.persist(&guard);
    guard.for_ipc()
}

#[tauri::command]
pub fn next_theme(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.theme_index = (cat.theme_index + 1) % PALETTES.len();
        }
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn set_theme(theme_index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.theme_index = theme_index % PALETTES.len();
        }
    });
    app_state.snapshot()
}

#[tauri::command]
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

#[tauri::command]
pub fn toggle_pin(window: WebviewWindow, app_state: State<'_, AppStateWrapper>) -> bool {
    let mut guard = app_state.state.lock().unwrap();
    guard.is_pinned = !guard.is_pinned;
    let is_pinned = guard.is_pinned;
    app_state.persist(&guard);

    if let Err(err) = window.set_always_on_top(is_pinned) {
        eprintln!("Failed to set_always_on_top({is_pinned}): {err}");
    }
    is_pinned
}

#[tauri::command]
pub fn add_todo(text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let now = Local::now().naive_local();
    mutate_and_save(&app_state, |state| {
        actions::add_todo(state, &text, now);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn toggle_todo(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_todo(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn delete_todo(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_todo(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command]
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

#[tauri::command]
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

#[tauri::command]
pub fn toggle_todo_pin(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_pinned(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn move_todo(id: String, delta: i32, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_todo(state, &id, delta);
    });
    app_state.snapshot()
}

#[tauri::command]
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

#[tauri::command]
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

#[tauri::command]
pub fn clear_completed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::clear_completed(state);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn toggle_completed_collapsed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_completed_section(state);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn toggle_subtasks_collapsed(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_subtasks_collapsed(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn add_subtask(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::add_subtask(state, &id);
    });
    app_state.snapshot()
}

#[tauri::command]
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

#[tauri::command]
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

#[tauri::command]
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

#[tauri::command]
pub fn create_category(kind: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let cat_type = CategoryType::from_key(&kind);
    mutate_and_save(&app_state, |state| {
        actions::create_category(state, cat_type);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn delete_category(index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_category(state, index);
    });
    // 被删掉的可能正是那个私密分类，别让它的密钥留在内存里。
    app_state.forget_all_session_keys();
    app_state.snapshot()
}

#[tauri::command]
pub fn toggle_timeline_tab(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_timeline_visibility(state);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn toggle_secret_tab(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_secret_visibility(state);
    });
    // 隐藏私密标签会顺带上锁（见 actions::toggle_secret_visibility）。
    app_state.forget_all_session_keys();
    app_state.snapshot()
}

#[tauri::command]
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

#[tauri::command]
pub fn move_category(index: usize, delta: i32, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_category(state, index, delta);
    });
    app_state.snapshot()
}

/// 把正文写进当前分类的 `memo_text`，只有普通便签接受写入。
///
/// `memo_text` 对私密分类必须恒为空 —— `set_secret_pin` 会刻意清空它，因为私密正文
/// 只能存在于 `secret` 密文信封里。缺少这道守卫时，"当前分类"在调用时才解析
/// `active_index`，切换到私密标签后落地的防抖写入会把明文直接写进 `memo_text`，
/// 绕过整套加密并经 IPC 回传（`for_ipc()` 只剥离密文字段，不管 `memo_text`）。
///
/// 抽成自由函数是为了能在没有 `State` 的情况下测到这条不变量。
///
/// 按 id 定位而不是按 `active_index`：前端每 400ms 才推一次正文，最后一次推送常常在
/// 用户已经切走之后才到。用下标解析等于把它写进"现在排在前面"的那条便签，正文就跑到
/// 别人身上去了；带上 id，迟到的写入只能落回它自己的便签，找不到就当无事发生。
fn write_memo_text(state: &mut AppState, cat_id: &str, text: String) -> bool {
    match state.categories.iter_mut().find(|c| c.id == cat_id) {
        Some(cat) if cat.cat_type == CategoryType::Normal => {
            cat.memo_text = text;
            true
        }
        _ => false,
    }
}

#[tauri::command]
pub fn update_memo(
    cat_id: String,
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> AppState {
    // 连续打字合并成一步撤销，但 tag 里带上 id：换一条便签就另起一步。
    mutate_and_save_coalesced(&app_state, &format!("memo:{cat_id}"), |state| {
        write_memo_text(state, &cat_id, text);
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn unlock_secret(pin: String, app_state: State<'_, AppStateWrapper>) -> Result<String, String> {
    app_state.check_unlock_allowed()?;

    // 先把信封拷出来再放开状态锁。Argon2id 要跑几十毫秒，此前这段是**握着全局状态
    // mutex** 跑的：自动解锁每次输入变化都发一次尝试，于是整个界面（连待办、备忘这些
    // 与私密无关的操作）都跟着一起卡。
    let (cat_id, sealed) = {
        let guard = app_state.state.lock().unwrap();
        let cat = guard
            .categories
            .get(guard.active_index)
            .ok_or("找不到当前分类")?;
        if cat.cat_type != CategoryType::Secret {
            return Err("当前不是私密分类".to_string());
        }
        // 从前这里会接受任意 PIN 并直接返回 memo_text，而随手输入的字符串会在下次
        // 编辑时被静默采纳为真正的 PIN。界面上写着「加密保护」，实际谁都能进，
        // 且首次的一个笔误会永久变成 PIN。未设 PIN 是一个独立状态，交给前端的
        // 首次设置流程处理，不能在解锁这条路上放行。
        let sealed = cat.secret.clone().ok_or("尚未设置 PIN")?;
        (cat.id.clone(), sealed)
    };

    let (plaintext, key) = match crypto::open_and_keep(&pin, &sealed) {
        Ok(opened) => opened,
        Err(err) => {
            // 只有「PIN 不对」才计入冷却。信封损坏这类错误重试多少次结果都一样，
            // 把它算进去只会让用户在一个必然失败的操作上白等。
            if err == crypto::CryptoError::WrongPin {
                app_state.note_unlock_failure();
            }
            return Err(err.to_string());
        }
    };
    app_state.note_unlock_success();

    // 派生期间锁是放开的，用户可能已经切走了标签 —— 而切换会把私密分类重新上锁。
    // 那就不要偷偷把它重新解锁，也不要把明文交出去。
    let mut guard = app_state.state.lock().unwrap();
    let still_active = guard
        .categories
        .get(guard.active_index)
        .is_some_and(|cat| cat.id == cat_id);
    if !still_active {
        return Err("已切换分类，请重新解锁".to_string());
    }
    let idx = guard.active_index;
    if let Some(cat) = guard.categories.get_mut(idx) {
        cat.unlocked_text = Some(plaintext.clone());
        cat.session_pin = Some(pin);
    }
    // 记下这把钥匙：后面每次保存正文就不必再跑一轮 KDF（见 update_secret_memo）。
    app_state.remember_session_key(&cat_id, key);
    Ok(plaintext)
}

/// 会话内已解锁时取回明文。
///
/// `unlocked_text` 是 `serde(skip)`，任何状态快照里都没有它 —— 否则每切一次分类、
/// 每换一次主题都会把私密正文顺路捎过一遍 IPC。前端在快照说「已解锁但手上没有
/// 正文」时显式调这条命令，明文只在 unlock_secret 与这里两条路径上过桥。
#[tauri::command]
pub fn get_secret_text(app_state: State<'_, AppStateWrapper>) -> Result<String, String> {
    let guard = app_state.state.lock().unwrap();
    let cat = guard
        .categories
        .get(guard.active_index)
        .ok_or("找不到当前分类")?;
    if cat.cat_type != CategoryType::Secret {
        return Err("当前不是私密分类".to_string());
    }
    cat.unlocked_text
        .clone()
        .ok_or_else(|| "尚未解锁或会话已过期".to_string())
}

/// 时间轴的一行。文案与分桶全部由后端算好，前端只负责渲染。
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

/// 把 (桶, 行) 序列按首次出现顺序归组。
///
/// 不能只和上一组比较：timeline_entries 的排序把 completed 放在最前一位，已完成
/// 条目会排在全部未完成条目之后，同一个桶因此可能出现两段。桶最多 8 个，线性
/// 查找足够。抽成自由函数是为了能在没有 State 的情况下测试。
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

/// 时间轴分组。
///
/// 前端此前手写了一套五桶逻辑，把 7 天以后的条目全塞进「今日日程」，而且三个
/// 周期药丸对有截止时间的条目完全不生效。后端的 classify + Period::matches 早已
/// 正确实现且有测试，只是从未暴露成命令。这里把它接出来，前端不再自行分桶。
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

/// 判定调用方是否有权改写私密分类的 PIN，顺带校验新 PIN 本身是否合规。
///
/// 抽成自由函数是为了可测 —— Tauri 命令需要 `State<AppStateWrapper>`，在单元测试里
/// 构造不出来，这也正是 `commands.rs` 长期零覆盖的原因。安全判定不该躺在测不到的地方。
pub fn authorize_pin_change(
    existing: Option<&crypto::SecretBox>,
    session_pin: Option<&str>,
    old_pin: Option<&str>,
    new_pin: &str,
) -> Result<(), String> {
    crypto::validate_new_pin(new_pin).map_err(|e| e.to_string())?;

    // 已经存在密文时必须先证明有权改动它：要么本次会话已解锁（session_pin 能开箱），
    // 要么调用方显式给出旧 PIN。否则任意调用方都能覆盖 cat.secret，而旧密文不留
    // 副本 —— 那是不可恢复的数据销毁，不只是越权。
    if let Some(prev) = existing {
        let proof = session_pin.or(old_pin).ok_or("请先解锁，或提供原 PIN")?;
        crypto::open(proof, prev).map_err(|_| "原 PIN 不正确".to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_secret_pin(
    pin: String,
    text: String,
    old_pin: Option<String>,
    app_state: State<'_, AppStateWrapper>,
) -> Result<AppState, String> {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    let cat = guard.categories.get_mut(idx).ok_or("找不到当前分类")?;
    if cat.cat_type != CategoryType::Secret {
        return Err("当前不是私密分类".to_string());
    }

    authorize_pin_change(
        cat.secret.as_ref(),
        cat.session_pin.as_deref(),
        old_pin.as_deref(),
        &pin,
    )?;

    let (sealed, key) = crypto::seal_and_keep(&pin, &text).map_err(|e| e.to_string())?;
    let cat_id = cat.id.clone();
    cat.secret = Some(sealed);
    cat.unlocked_text = Some(text);
    cat.session_pin = Some(pin);
    cat.memo_text.clear();

    // 改 PIN 会换 salt，旧钥匙从这一刻起配不上新信封（crypto::SessionKey::fits 会拦），
    // 这里直接用新派生出来的那把覆盖掉。
    app_state.remember_session_key(&cat_id, key);
    app_state.persist(&guard);
    Ok(guard.for_ipc())
}

#[tauri::command]
pub fn update_secret_memo(
    cat_id: String,
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<(), String> {
    let mut guard = app_state.state.lock().unwrap();
    // 同 write_memo_text：按 id 定位。防抖写入迟到时，按 active_index 解析会把这条
    // 便签的正文封进另一条私密便签的信封里 —— 用对方的 PIN 才能打开，等于丢了。
    let cat = guard
        .categories
        .iter_mut()
        .find(|c| c.id == cat_id)
        .ok_or("找不到这条便签")?;
    if cat.cat_type != CategoryType::Secret {
        return Err("当前不是私密分类".to_string());
    }

    let Some(pin) = cat.session_pin.clone() else {
        return Err("尚未解锁或会话已过期".to_string());
    };

    // 前端每 600ms 推一次正文，此前每次都要跑一整轮 Argon2id（19MB 分配 + 几十毫秒）
    // 才能换一个 nonce —— 而 PIN 和 salt 在编辑期间都没变，派生出来的是同一把钥匙。
    // 解锁时缓存的那把还配得上当前信封就直接用，跑不到 KDF。
    let cached = app_state.session_key(&cat_id);
    let sealed = match (cached, &cat.secret) {
        (Some(key), Some(prev)) if key.fits(prev) => {
            crypto::seal_with_session(&key, &text).map_err(|e| e.to_string())?
        }
        (_, Some(prev)) => crypto::reseal(&pin, prev, &text).map_err(|e| e.to_string())?,
        (_, None) => crypto::seal(&pin, &text).map_err(|e| e.to_string())?,
    };

    cat.secret = Some(sealed);
    cat.unlocked_text = Some(text);
    app_state.persist(&guard);
    Ok(())
}

#[tauri::command]
pub fn lock_secret(app_state: State<'_, AppStateWrapper>) -> AppState {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    let mut locked_id = None;
    if let Some(cat) = guard.categories.get_mut(idx) {
        cat.lock();
        locked_id = Some(cat.id.clone());
    }
    if let Some(id) = locked_id {
        // 上锁不只是清明文：会话密钥也必须跟着扔掉，否则「锁了」只锁了界面。
        app_state.forget_session_key(&id);
    }
    guard.for_ipc()
}

#[tauri::command]
pub fn set_timeline_scope(scope: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.timeline_scope = scope;
        }
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn set_timeline_period(period: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.timeline_period = period;
        }
    });
    app_state.snapshot()
}

#[tauri::command]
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

#[tauri::command]
pub fn export_backup(
    include_secrets: bool,
    app_state: State<'_, AppStateWrapper>,
) -> Result<String, String> {
    let guard = app_state.state.lock().unwrap();
    storage::export_backup(&guard, Local::now().naive_local(), include_secrets)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_backup(
    content: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<AppState, String> {
    let state = storage::import_backup(&content, Local::now().naive_local())?;
    app_state.snapshot_for_undo();
    app_state.forget_all_session_keys();
    let mut guard = app_state.state.lock().unwrap();
    *guard = state;
    app_state.persist(&guard);
    Ok(guard.for_ipc())
}

/// 把数据重置为初始示例内容。
///
/// 只由前端在用户确认之后调用（入口是托盘调试菜单里的「重置为初始数据」）。走
/// mutate_and_save，所以和其它破坏性操作一样先进撤销栈：托盘此前是直接改写受管状态
/// 再落盘的，清空之后没有任何回头路。
#[tauri::command]
pub fn reset_to_seed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |s| {
        *s = storage::get_seed_state(Local::now().naive_local());
    });
    app_state.forget_all_session_keys();
    app_state.snapshot()
}

#[tauri::command]
pub fn undo(app_state: State<'_, AppStateWrapper>) -> Result<AppState, String> {
    if let Some(prev) = app_state.pop_undo() {
        // 撤销出来的快照是脱敏过的（session_pin 已被抹掉），任何缓存的钥匙都不该
        // 再参与封装。
        app_state.forget_all_session_keys();
        let mut guard = app_state.state.lock().unwrap();
        *guard = prev;
        app_state.persist(&guard);
        Ok(guard.for_ipc())
    } else {
        Err("没有可撤销的动作".to_string())
    }
}

#[tauri::command]
pub fn close_window(window: WebviewWindow) {
    let _ = window.hide();
}

#[tauri::command]
pub fn exit_app(app: AppHandle, window: WebviewWindow, app_state: State<'_, AppStateWrapper>) {
    let _ = persist_window_geometry(&window, &app_state);
    app.exit(0);
}

#[tauri::command]
pub fn minimize_window(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn start_dragging(window: WebviewWindow) {
    let _ = window.start_dragging();
}

/// 保存当前原生窗口的实际位置和尺寸。窗口移动/缩放事件由前端节流后调用，
/// 不进入内容撤销栈，但和便签数据一起原子落盘。
#[tauri::command]
pub fn save_window_geometry(
    window: WebviewWindow,
    app_state: State<'_, AppStateWrapper>,
) -> Result<(), String> {
    persist_window_geometry(&window, &app_state)
}

pub(crate) fn persist_window_geometry<R: Runtime>(
    window: &WebviewWindow<R>,
    app_state: &AppStateWrapper,
) -> Result<(), String> {
    let position = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let mut guard = app_state.state.lock().unwrap();
    guard.window_geometry = Some(normalized_geometry(position, size));
    app_state.persist(&guard);
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct DockInfoPayload {
    pub side: String,
    pub is_near_edge: bool,
    pub screen_width: i32,
    pub screen_height: i32,
    pub window_x: i32,
    pub window_y: i32,
    pub window_width: u32,
    pub window_height: u32,
}

#[tauri::command]
pub fn get_window_dock_info(window: WebviewWindow) -> Result<DockInfoPayload, String> {
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No monitor found".to_string())?;

    let mon_size = monitor.size();
    let mon_pos = monitor.position();
    let win_pos = window.outer_position().map_err(|e| e.to_string())?;
    let win_size = window.outer_size().map_err(|e| e.to_string())?;
    let scale = monitor.scale_factor();

    // 贴边感应阈值 (65 逻辑像素)
    let threshold = (65.0 * scale) as i32;
    let right_edge = mon_pos.x + mon_size.width as i32;
    let win_right = win_pos.x + win_size.width as i32;

    let is_near_right = win_right >= (right_edge - threshold);
    let is_near_left = win_pos.x <= (mon_pos.x + threshold);

    let side = if is_near_right {
        "right".to_string()
    } else if is_near_left {
        "left".to_string()
    } else {
        "none".to_string()
    };

    Ok(DockInfoPayload {
        side,
        is_near_edge: is_near_right || is_near_left,
        screen_width: mon_size.width as i32,
        screen_height: mon_size.height as i32,
        window_x: win_pos.x,
        window_y: win_pos.y,
        window_width: win_size.width,
        window_height: win_size.height,
    })
}

/// 左侧贴边收起前的窗口物理宽度，0 表示本次运行还没记录过。
///
/// 左侧收起要把窗口压成书签宽度，所以展开时必须自己把宽度放回去 —— 此前放回的是
/// 硬编码的 328 逻辑像素，用户手动拉宽过的窗口只要在左侧收一次再展开就被抹回默认值。
static EXPANDED_WIDTH_PX: AtomicU32 = AtomicU32::new(0);

/// 默认窗口宽度（逻辑像素），没有记录可用时的兜底。
const DEFAULT_WINDOW_WIDTH: f64 = 328.0;

/// 判断某个物理宽度是不是「展开状态」的宽度。
///
/// 收起态的窗口只有书签那么宽，把它记成展开宽度的话，下次展开就还是一条窄条。
/// 留一倍余量，避免书签宽度本身发生变化时误判。
fn looks_expanded(width_px: u32, tab_px: u32) -> bool {
    width_px > tab_px.saturating_mul(2)
}

/// 展开时应该恢复到的物理宽度。
fn width_to_restore(remembered_px: u32, tab_px: u32, scale: f64) -> u32 {
    if looks_expanded(remembered_px, tab_px) {
        remembered_px
    } else {
        ((DEFAULT_WINDOW_WIDTH * scale) as u32).max(tab_px.saturating_add(1))
    }
}

fn normalized_geometry(
    position: tauri::PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
) -> crate::models::Geometry {
    crate::models::Geometry {
        x: position.x,
        y: position.y,
        width: size.width.max(50),
        height: size.height.max(200),
    }
}

#[tauri::command]
pub fn set_window_dock_state(
    window: WebviewWindow,
    side: String,
    state: String,
    tab_width: Option<u32>,
) -> Result<(), String> {
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No monitor found".to_string())?;

    let mon_size = monitor.size();
    let mon_pos = monitor.position();
    let win_pos = window.outer_position().map_err(|e| e.to_string())?;
    let win_size = window.outer_size().map_err(|e| e.to_string())?;
    let scale = monitor.scale_factor();

    // 书签栏默认宽度 58px
    let tab_px = ((tab_width.unwrap_or(58) as f64) * scale) as i32;
    let tab_px_u32 = tab_px.max(1) as u32;

    // 收起之前先把当前宽度记下来，展开时按它恢复。两侧都记：右侧收起不改宽度，
    // 但用户可能先在右侧拉宽、再切到左侧去收起。
    if state == "collapsed" && looks_expanded(win_size.width, tab_px_u32) {
        EXPANDED_WIDTH_PX.store(win_size.width, Ordering::Relaxed);
    }
    let remembered = EXPANDED_WIDTH_PX.load(Ordering::Relaxed);

    if side == "right" {
        let right_edge = mon_pos.x + mon_size.width as i32;
        let target_x = if state == "collapsed" {
            // 收起状态：窗口整体右移，仅在屏幕右边缘露出一列 58px 的书签标签
            right_edge - tab_px
        } else {
            // 展开状态：完整窗口滑入屏幕内部贴右。
            // 窗口可能还停在「被压成书签宽度」的状态（上一次是在左侧收起的，那条路径
            // 会改宽度）。不先恢复宽度的话，右侧展开出来的是一条 58px 宽的窗口，而且
            // 右侧这条分支永远不改宽度，用户再怎么点也回不来。
            let mut width = win_size.width;
            if !looks_expanded(width, tab_px_u32) {
                width = width_to_restore(remembered, tab_px_u32, scale);
                let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                    width,
                    height: win_size.height,
                }));
            }
            right_edge - width as i32
        };
        let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
            x: target_x,
            y: win_pos.y,
        }));
    } else if side == "left" {
        if state == "collapsed" {
            // 左侧收起：窗口定位在左边，宽度收窄为标签宽度
            let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                x: mon_pos.x,
                y: win_pos.y,
            }));
            let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                width: tab_px as u32,
                height: win_size.height,
            }));
        } else {
            // 左侧展开：恢复收起前的宽度（没有记录时才退回默认宽度）
            let full_width = width_to_restore(remembered, tab_px_u32, scale);
            let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
                x: mon_pos.x,
                y: win_pos.y,
            }));
            let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
                width: full_width,
                height: win_size.height,
            }));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Category;

    const GOOD_PIN: &str = "hunter2!";

    fn sealed(pin: &str) -> crypto::SecretBox {
        crypto::seal(pin, "机密正文").unwrap()
    }

    #[test]
    fn first_time_setup_needs_no_proof() {
        assert!(authorize_pin_change(None, None, None, GOOD_PIN).is_ok());
    }

    #[test]
    fn a_short_pin_is_refused() {
        let err = authorize_pin_change(None, None, None, "123").unwrap_err();
        assert!(
            err.contains("至少"),
            "错误信息应说明长度要求，实际是：{err}"
        );
    }

    #[test]
    fn overwriting_an_existing_secret_without_any_proof_is_refused() {
        // 这是修掉的那个洞：不校验就覆盖 cat.secret，旧密文不留副本，不可恢复。
        let existing = sealed("原始PIN123");
        let err = authorize_pin_change(Some(&existing), None, None, GOOD_PIN).unwrap_err();
        assert!(err.contains("解锁"), "实际是：{err}");
    }

    #[test]
    fn a_wrong_old_pin_is_refused() {
        let existing = sealed("原始PIN123");
        let err =
            authorize_pin_change(Some(&existing), None, Some("猜错了吧"), GOOD_PIN).unwrap_err();
        assert!(err.contains("原 PIN 不正确"), "实际是：{err}");
    }

    #[test]
    fn the_correct_old_pin_authorizes_the_change() {
        let existing = sealed("原始PIN123");
        assert!(authorize_pin_change(Some(&existing), None, Some("原始PIN123"), GOOD_PIN).is_ok());
    }

    #[test]
    fn an_unlocked_session_authorizes_the_change() {
        // 会话内已解锁过（session_pin 由 unlock_secret 在验证成功后写入），
        // 就不必再让用户重输一次旧 PIN。
        let existing = sealed("原始PIN123");
        assert!(authorize_pin_change(Some(&existing), Some("原始PIN123"), None, GOOD_PIN).is_ok());
    }

    #[test]
    fn repeated_wrong_pins_start_costing_time() {
        // 自动解锁在 PIN 达到长度后每次输入变化都发一次尝试，每次都是一整轮
        // Argon2id。头几次不罚（少按一位太常见），之后必须递增地拖慢。
        assert_eq!(unlock_cooldown(0), Duration::ZERO);
        assert_eq!(unlock_cooldown(FREE_UNLOCK_ATTEMPTS - 1), Duration::ZERO);
        // 免罚额度要装得下"自动解锁把前缀试出去"的那几次，否则用户打完整个 PIN 的
        // 那一次反而被冷却挡住。4 位起的 PIN 最长常见到 8 位，留 5 次够用。
        const { assert!(FREE_UNLOCK_ATTEMPTS >= 5) };
        assert_eq!(
            unlock_cooldown(FREE_UNLOCK_ATTEMPTS),
            Duration::from_secs(1)
        );
        assert_eq!(
            unlock_cooldown(FREE_UNLOCK_ATTEMPTS + 3),
            Duration::from_secs(8)
        );
        // 必须封顶：真忘了 PIN 的用户不该被锁进一个越来越长的等待。
        let capped = unlock_cooldown(FREE_UNLOCK_ATTEMPTS + 5);
        assert_eq!(capped, Duration::from_secs(32));
        assert_eq!(unlock_cooldown(9999), capped);
    }

    #[test]
    fn the_cooldown_lets_you_try_again_once_it_elapses() {
        let base = Instant::now();
        // 没到罚分线：任何时候都能试。
        assert_eq!(cooldown_remaining(1, Some(base), base), None);
        // 刚失败：还要等满一整段。
        let left = cooldown_remaining(FREE_UNLOCK_ATTEMPTS, Some(base), base).unwrap();
        assert_eq!(left, Duration::from_secs(1));
        // 等够了就放行。
        assert_eq!(
            cooldown_remaining(
                FREE_UNLOCK_ATTEMPTS,
                Some(base),
                base + Duration::from_secs(1)
            ),
            None
        );
        // 没有失败记录时不该凭次数把人拦住。
        assert_eq!(cooldown_remaining(FREE_UNLOCK_ATTEMPTS, None, base), None);
    }

    #[test]
    fn a_stale_session_pin_does_not_authorize_the_change() {
        let existing = sealed("原始PIN123");
        let err =
            authorize_pin_change(Some(&existing), Some("过期的PIN"), None, GOOD_PIN).unwrap_err();
        assert!(err.contains("原 PIN 不正确"), "实际是：{err}");
    }

    #[test]
    fn the_length_check_runs_before_the_proof_check() {
        // 否则「旧 PIN 正确但新 PIN 太短」会先花一次 Argon2 才拒绝。
        let existing = sealed("原始PIN123");
        let err = authorize_pin_change(Some(&existing), None, None, "1").unwrap_err();
        assert!(err.contains("至少"), "实际是：{err}");
    }

    #[test]
    fn a_failed_save_is_recorded_instead_of_being_dropped() {
        // 此前每处持久化都是 `let _ = save_app_state(..)`，磁盘满 / 文件被占用
        // 一律无声吞掉，界面照旧显示保存成功。
        let wrapper = AppStateWrapper::new(AppState::default(), None);
        assert!(
            wrapper.take_save_error().is_none(),
            "初始状态不该有待报错误"
        );

        wrapper.report_save_error("写入失败：磁盘空间不足");

        assert_eq!(
            wrapper.take_save_error().as_deref(),
            Some("写入失败：磁盘空间不足")
        );
        // take 语义：只上报一次，不会每次启动重复弹同一条陈旧告警。
        assert!(wrapper.take_save_error().is_none());
    }

    #[test]
    fn a_save_failure_without_an_app_handle_still_leaves_a_record() {
        // setup 注入句柄之前（或句柄取不到时）emit 无处可去，记录必须仍然留下，
        // 由下一次 get_initial_data 补报。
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
        // 这是修掉的那个洞：切换到私密标签后落地的防抖写入会把明文写进 memo_text，
        // 绕过 XChaCha20-Poly1305 信封直接落盘，并经 IPC 回传给前端。
        let mut state = state_with(&[CategoryType::Normal, CategoryType::Secret]);
        state.active_index = 1;
        let secret_id = state.categories[1].id.clone();

        assert!(!write_memo_text(
            &mut state,
            &secret_id,
            "银行卡密码".to_string()
        ));
        assert!(
            state.categories[1].memo_text.is_empty(),
            "私密分类的 memo_text 必须恒为空，实际是：{}",
            state.categories[1].memo_text
        );
    }

    #[test]
    fn todo_and_timeline_categories_are_refused_too() {
        // 它们不渲染 MemoView，写进去的正文没有任何界面能显示或删除。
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
        // 用户在第一条便签里打字，400ms 的防抖还没落地就切到了第二条。
        // 按 active_index 解析会把这段正文写进第二条；按 id 只会写回第一条。
        let mut state = state_with(&[CategoryType::Normal, CategoryType::Normal]);
        let first = state.categories[0].id.clone();
        state.active_index = 1;

        assert!(write_memo_text(
            &mut state,
            &first,
            "迟到的正文".to_string()
        ));
        assert_eq!(state.categories[0].memo_text, "迟到的正文");
        assert!(
            state.categories[1].memo_text.is_empty(),
            "正文跑到了当前显示的那条便签上：{}",
            state.categories[1].memo_text
        );
    }

    #[test]
    fn a_write_for_a_category_that_is_already_gone_is_dropped() {
        // 删除分类之后迟到的那次写入：不该凭下标落到别人身上，也不该 panic。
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
        // 停下手的那个时刻是用户心里的"一步"边界，那份状态值得单独留住。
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
        // 不带 id 的 tag 会把"在另一条便签里接着打字"并进上一条的那一步里，
        // 撤销就会一次退掉两条便签的改动。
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
        // 否则连打十分钟只留一步，一次 Ctrl+Z 把十分钟全退掉。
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
        // timeline_entries 的排序把 completed 放在最前一位，所以「未完成的今天」
        // 和「已完成的今天」之间会夹着别的桶。只跟上一组比较会产出两个 id 相同
        // 的分组，前端 v-for 的 key 就重复了。
        use datetime::Bucket;
        let groups = assemble_groups(
            vec![
                (Bucket::Today, row("未完成甲", false)),
                (Bucket::Tomorrow, row("未完成乙", false)),
                (Bucket::Today, row("已完成丙", true)),
            ],
            at(2026, 8, 22),
        );

        assert_eq!(groups.len(), 2, "同一个桶必须合成一组");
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
        // 前端据此显示「当前筛选下没有日程」，而不是渲染五个空标题。
        assert!(assemble_groups(vec![], at(2026, 8, 22)).is_empty());
    }

    #[test]
    fn group_titles_come_from_the_backend_bucket_labels() {
        use datetime::Bucket;
        let groups = assemble_groups(vec![(Bucket::Today, row("甲", false))], at(2026, 8, 22));
        assert_eq!(groups[0].title, "今日待办 (8月22日)");
    }

    #[test]
    fn expanding_restores_the_width_the_user_had_before_collapsing() {
        let tab = 58;
        // 用户把窗口拉到 900：展开时必须回到 900，而不是默认的 328。
        assert_eq!(width_to_restore(900, tab, 1.0), 900);
        // 本次运行还没记录过（启动后第一次就在左侧展开）：退回默认宽度。
        assert_eq!(width_to_restore(0, tab, 1.0), 328);
        // 记下的是收起态的宽度，不能当成展开宽度用，否则展开还是一条窄条。
        assert_eq!(width_to_restore(tab, tab, 1.0), 328);
        // 高 DPI 下兜底宽度要跟着缩放走。
        assert_eq!(width_to_restore(0, tab * 2, 2.0), 656);
    }

    #[test]
    fn a_collapsed_width_is_never_mistaken_for_an_expanded_one() {
        assert!(!looks_expanded(58, 58));
        assert!(!looks_expanded(0, 58));
        assert!(looks_expanded(328, 58));
        // 兜底宽度本身必须能通过「已展开」判断，否则会被下一次收起当成窄条丢掉。
        let tab = 58;
        assert!(looks_expanded(width_to_restore(0, tab, 1.0), tab));
    }

    #[test]
    fn window_geometry_respects_minimum_dimensions() {
        let geometry = normalized_geometry(
            tauri::PhysicalPosition::new(-12, 34),
            tauri::PhysicalSize::new(1, 2),
        );
        assert_eq!(geometry.x, -12);
        assert_eq!(geometry.y, 34);
        assert_eq!(geometry.width, 50);
        assert_eq!(geometry.height, 200);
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
}
