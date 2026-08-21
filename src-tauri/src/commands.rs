use crate::actions;
use crate::crypto;
use crate::datetime::{self, DayCell, Preset};
use crate::models::{AppState, CategoryType, PALETTES};
use crate::storage;
use chrono::Local;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

pub struct AppStateWrapper {
    pub state: Mutex<AppState>,
    pub undo_stack: Mutex<Vec<AppState>>,
}

impl AppStateWrapper {
    pub fn new(initial: AppState) -> Self {
        AppStateWrapper {
            state: Mutex::new(initial),
            undo_stack: Mutex::new(Vec::new()),
        }
    }

    pub fn snapshot_for_undo(&self) {
        let current = self.state.lock().unwrap().clone();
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
}

#[derive(Debug, Serialize)]
pub struct InitPayload {
    pub state: AppState,
    pub palettes: Vec<crate::models::PaletteDef>,
    pub now_iso: String,
}

#[tauri::command]
pub fn get_initial_data(app_state: State<'_, AppStateWrapper>) -> InitPayload {
    let state = app_state.state.lock().unwrap().clone();
    InitPayload {
        state,
        palettes: PALETTES.to_vec(),
        now_iso: datetime::to_iso(Local::now().naive_local()),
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
    guard.active_index = index;
    guard.clamp_active();
    let _ = storage::save_app_state(&guard);
    guard.clone()
}

#[tauri::command]
pub fn next_theme(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.theme_index = (cat.theme_index + 1) % PALETTES.len();
        }
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_theme(theme_index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.theme_index = theme_index % PALETTES.len();
        }
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn toggle_pin(app_handle: AppHandle, app_state: State<'_, AppStateWrapper>) -> bool {
    let mut guard = app_state.state.lock().unwrap();
    guard.is_pinned = !guard.is_pinned;
    let is_pinned = guard.is_pinned;
    let _ = storage::save_app_state(&guard);

    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.set_always_on_top(is_pinned);
    }
    is_pinned
}

#[tauri::command]
pub fn add_todo(text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let now = Local::now().naive_local();
    mutate_and_save(&app_state, |state| {
        actions::add_todo(state, &text, now);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn toggle_todo(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_todo(state, &id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn delete_todo(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_todo(state, &id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn update_todo_text(id: String, text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::set_text(state, &id, &text);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_todo_due(id: String, due: Option<String>, app_state: State<'_, AppStateWrapper>) -> AppState {
    let parsed_due = due.as_deref().and_then(datetime::parse_flexible);
    mutate_and_save(&app_state, |state| {
        actions::set_due(state, &id, parsed_due);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn toggle_todo_pin(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_pinned(state, &id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn move_todo(id: String, delta: i32, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_todo(state, &id, delta);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn reorder_todo(from_id: String, to_id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::reorder_todo(state, &from_id, &to_id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn clear_completed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::clear_completed(state);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn toggle_completed_collapsed(app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_completed_section(state);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn toggle_subtasks_collapsed(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_subtasks_collapsed(state, &id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn add_subtask(id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::add_subtask(state, &id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn toggle_subtask(id: String, subtask_id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::toggle_subtask(state, &id, &subtask_id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn delete_subtask(id: String, subtask_id: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_subtask(state, &id, &subtask_id);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn update_subtask_text(id: String, subtask_id: String, text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::set_subtask_text(state, &id, &subtask_id, &text);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn create_category(kind: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let cat_type = CategoryType::from_key(&kind);
    mutate_and_save(&app_state, |state| {
        actions::create_category(state, cat_type);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn delete_category(index: usize, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::delete_category(state, index);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn rename_category(index: usize, name: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        if let Some(cat) = state.categories.get_mut(index) {
            let t = name.trim();
            if !t.is_empty() {
                cat.name = t.to_string();
            }
        }
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn move_category(index: usize, delta: i32, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        actions::move_category(state, index, delta);
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn update_memo(text: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    if let Some(cat) = guard.categories.get_mut(idx) {
        cat.memo_text = text;
    }
    let _ = storage::save_app_state(&guard);
    guard.clone()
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
        cat.unlocked_text = Some(cat.memo_text.clone());
        cat.session_pin = Some(pin);
        Ok(cat.memo_text.clone())
    }
}

#[tauri::command]
pub fn set_secret_pin(pin: String, text: String, app_state: State<'_, AppStateWrapper>) -> Result<AppState, String> {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    let cat = guard.categories.get_mut(idx).ok_or("找不到当前分类")?;
    if cat.cat_type != CategoryType::Secret {
        return Err("当前不是私密分类".to_string());
    }

    let sealed = crypto::seal(&pin, &text).map_err(|e| e.to_string())?;
    cat.secret = Some(sealed);
    cat.unlocked_text = Some(text);
    cat.session_pin = Some(pin);
    cat.memo_text.clear();

    let _ = storage::save_app_state(&guard);
    Ok(guard.clone())
}

#[tauri::command]
pub fn update_secret_memo(text: String, app_state: State<'_, AppStateWrapper>) -> Result<(), String> {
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
    guard.clone()
}

#[tauri::command]
pub fn set_timeline_scope(scope: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.timeline_scope = scope;
        }
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_timeline_period(period: String, app_state: State<'_, AppStateWrapper>) -> AppState {
    mutate_and_save(&app_state, |state| {
        let idx = state.active_index;
        if let Some(cat) = state.categories.get_mut(idx) {
            cat.timeline_period = period;
        }
    });
    app_state.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn add_timeline_item(cat_id: String, text: String, due: Option<String>, app_state: State<'_, AppStateWrapper>) -> AppState {
    let parsed_due = due.as_deref().and_then(datetime::parse_flexible);
    mutate_and_save(&app_state, |state| {
        actions::add_timeline_item(state, &cat_id, &text, parsed_due);
    });
    app_state.state.lock().unwrap().clone()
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
pub fn import_backup(content: String, app_state: State<'_, AppStateWrapper>) -> Result<AppState, String> {
    let state = storage::import_backup(&content, Local::now().naive_local())?;
    app_state.snapshot_for_undo();
    let mut guard = app_state.state.lock().unwrap();
    *guard = state;
    let _ = storage::save_app_state(&guard);
    Ok(guard.clone())
}

#[tauri::command]
pub fn undo(app_state: State<'_, AppStateWrapper>) -> Result<AppState, String> {
    if let Some(prev) = app_state.pop_undo() {
        let mut guard = app_state.state.lock().unwrap();
        *guard = prev;
        let _ = storage::save_app_state(&guard);
        Ok(guard.clone())
    } else {
        Err("没有可撤销的动作".to_string())
    }
}

#[tauri::command]
pub fn close_window(app_handle: AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.close();
    }
}

#[tauri::command]
pub fn minimize_window(app_handle: AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.minimize();
    }
}

#[tauri::command]
pub fn start_dragging(app_handle: AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.start_dragging();
    }
}
