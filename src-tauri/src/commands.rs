use crate::actions;
use crate::crypto;
use crate::datetime::{self, DayCell, Preset};
use crate::models::{AppState, CategoryType, PALETTES};
use crate::storage;
use chrono::Local;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, State, WebviewWindow};

pub struct AppStateWrapper {
    pub state: Mutex<AppState>,
    pub undo_stack: Mutex<Vec<AppState>>,
    /// 加载期的告警（数据损坏已回退 / 已重置为默认）。
    /// 用 take 语义只上报一次；启动时直接 emit 会赶在 webview 就绪之前丢掉。
    pub load_warning: Mutex<Option<String>>,
}

impl AppStateWrapper {
    pub fn new(initial: AppState, load_warning: Option<String>) -> Self {
        AppStateWrapper {
            state: Mutex::new(initial),
            undo_stack: Mutex::new(Vec::new()),
            load_warning: Mutex::new(load_warning),
        }
    }

    pub fn snapshot_for_undo(&self) {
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
        warning: app_state.load_warning.lock().unwrap().take(),
    }
}

fn mutate_and_save<F, R>(app_state: &State<'_, AppStateWrapper>, f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    app_state.snapshot_for_undo();
    let mut guard = app_state.state.lock().unwrap();
    let result = f(&mut guard);
    let _ = storage::save_app_state(&guard);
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
    }
    let _ = storage::save_app_state(&guard);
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
    let _ = storage::save_app_state(&guard);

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

#[tauri::command]
pub fn update_memo(text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.memo_text = text;
        }
    });
    app_state.snapshot()
}

#[tauri::command]
pub fn unlock_secret(pin: String, app_state: State<'_, AppStateWrapper>) -> Result<String, String> {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    let cat = guard.categories.get_mut(idx).ok_or("找不到当前分类")?;
    if cat.cat_type != CategoryType::Secret {
        return Err("当前不是私密分类".to_string());
    }

    if let Some(sealed) = &cat.secret {
        let plaintext = crypto::open(&pin, sealed).map_err(|e| e.to_string())?;
        cat.unlocked_text = Some(plaintext.clone());
        cat.session_pin = Some(pin);
        Ok(plaintext)
    } else {
        // 从前这里会接受任意 PIN 并直接返回 memo_text，而随手输入的字符串会在下次
        // 编辑时被静默采纳为真正的 PIN。界面上写着「加密保护」，实际谁都能进，
        // 且首次的一个笔误会永久变成 PIN。未设 PIN 是一个独立状态，交给前端的
        // 首次设置流程处理，不能在解锁这条路上放行。
        Err("尚未设置 PIN".to_string())
    }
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

    let sealed = crypto::seal(&pin, &text).map_err(|e| e.to_string())?;
    cat.secret = Some(sealed);
    cat.unlocked_text = Some(text);
    cat.session_pin = Some(pin);
    cat.memo_text.clear();

    let _ = storage::save_app_state(&guard);
    Ok(guard.for_ipc())
}

#[tauri::command]
pub fn update_secret_memo(
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<(), String> {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    let cat = guard.categories.get_mut(idx).ok_or("找不到当前分类")?;
    if cat.cat_type != CategoryType::Secret {
        return Err("当前不是私密分类".to_string());
    }

    let Some(pin) = cat.session_pin.clone() else {
        return Err("尚未解锁或会话已过期".to_string());
    };

    let sealed = if let Some(prev) = &cat.secret {
        crypto::reseal(&pin, prev, &text).map_err(|e| e.to_string())?
    } else {
        crypto::seal(&pin, &text).map_err(|e| e.to_string())?
    };

    cat.secret = Some(sealed);
    cat.unlocked_text = Some(text);
    let _ = storage::save_app_state(&guard);
    Ok(())
}

#[tauri::command]
pub fn lock_secret(app_state: State<'_, AppStateWrapper>) -> AppState {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    if let Some(cat) = guard.categories.get_mut(idx) {
        cat.lock();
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
pub fn export_backup(app_state: State<'_, AppStateWrapper>) -> Result<String, String> {
    let guard = app_state.state.lock().unwrap();
    storage::export_backup(&guard, Local::now().naive_local()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_backup(
    content: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<AppState, String> {
    let state = storage::import_backup(&content, Local::now().naive_local())?;
    app_state.snapshot_for_undo();
    let mut guard = app_state.state.lock().unwrap();
    *guard = state;
    let _ = storage::save_app_state(&guard);
    Ok(guard.for_ipc())
}

#[tauri::command]
pub fn undo(app_state: State<'_, AppStateWrapper>) -> Result<AppState, String> {
    if let Some(prev) = app_state.pop_undo() {
        let mut guard = app_state.state.lock().unwrap();
        *guard = prev;
        let _ = storage::save_app_state(&guard);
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
pub fn exit_app(app: AppHandle) {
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

    if side == "right" {
        let right_edge = mon_pos.x + mon_size.width as i32;
        let target_x = if state == "collapsed" {
            // 收起状态：窗口整体右移，仅在屏幕右边缘露出一列 58px 的书签标签
            right_edge - tab_px
        } else {
            // 展开状态：完整窗口滑入屏幕内部贴右
            right_edge - win_size.width as i32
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
            // 左侧展开：恢复完整 328px 宽度
            let full_width = (328.0 * scale) as u32;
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
}
