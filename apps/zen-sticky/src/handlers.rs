use crate::debounce::Debouncer;
use crate::platform::dock::{self, DockController, DockSide};
use crate::platform::{dialogs, window};
use crate::vm::{month_grid_to_vm, presets_to_vm, ViewModel};
use crate::{Bridge, MainWindow, ToastVm};
use chrono::{Datelike, Local};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use zen_core::blockformat::{apply_block_prefix, wrap_inline_selection};
use zen_core::datetime;
use zen_core::models::CategoryType;
use zen_core::Store;

#[derive(Clone, Copy)]
enum UndoAction {
    StoreUndo,
}

pub struct ToastManager {
    next_id: i32,
    model: Rc<VecModel<ToastVm>>,
    actions: Rc<RefCell<Vec<(i32, UndoAction)>>>,
}

impl ToastManager {
    pub fn new(model: Rc<VecModel<ToastVm>>) -> Self {
        Self {
            next_id: 0,
            model,
            actions: Rc::new(RefCell::new(Vec::new())),
        }
    }

    pub fn show(&mut self, msg: impl Into<String>, with_undo: bool) {
        self.next_id += 1;
        let id = self.next_id;
        let message: SharedString = msg.into().into();
        if with_undo {
            self.actions.borrow_mut().push((id, UndoAction::StoreUndo));
        }
        self.model.push(ToastVm {
            id,
            message,
            has_undo: with_undo,
        });

        let model_ref = Rc::clone(&self.model);
        let actions_ref = Rc::clone(&self.actions);
        slint::Timer::single_shot(Duration::from_secs(4), move || {
            dismiss_by_id(&model_ref, &actions_ref, id);
        });
    }

    pub fn dismiss(&self, id: i32) {
        dismiss_by_id(&self.model, &self.actions, id);
    }

    pub fn take_undo(&self, id: i32) -> bool {
        let mut acts = self.actions.borrow_mut();
        let found = acts.iter().position(|(tid, _)| *tid == id);
        if let Some(pos) = found {
            acts.remove(pos);
            drop(acts);
            dismiss_by_id(&self.model, &self.actions, id);
            true
        } else {
            false
        }
    }
}

fn dismiss_by_id(
    model: &Rc<VecModel<ToastVm>>,
    actions: &Rc<RefCell<Vec<(i32, UndoAction)>>>,
    id: i32,
) {
    for i in 0..model.row_count() {
        if let Some(row) = model.row_data(i) {
            if row.id == id {
                model.remove(i);
                break;
            }
        }
    }
    actions.borrow_mut().retain(|(tid, _)| *tid != id);
}

pub fn bind_handlers(
    win: &MainWindow,
    store: Arc<Store>,
    vm: Rc<RefCell<ViewModel>>,
    toasts: Rc<RefCell<ToastManager>>,
    dock_ctrl: Rc<DockController>,
) {
    let bridge = win.global::<Bridge>();

    // —— 窗口控制 ——
    {
        let w = win.as_weak();
        let dc = Rc::clone(&dock_ctrl);
        bridge.on_start_drag(move || {
            if let Some(win) = w.upgrade() {
                dc.cancel_collapse();
                let b = win.global::<Bridge>();
                if b.get_dock_side() != "none" {
                    b.set_dock_side("none".into());
                    b.set_is_collapsed(false);
                }
                window::start_drag(&win);
            }
        });
    }

    {
        let w = win.as_weak();
        bridge.on_start_resize(move |edge| {
            if let Some(win) = w.upgrade() {
                window::start_resize(&win, &edge);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_toggle_pin(move || {
            let pinned = s.toggle_window_pinned();
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
                t.borrow_mut().show(
                    if pinned {
                        "已开启固定置顶"
                    } else {
                        "已取消固定置顶"
                    },
                    false,
                );
            }
        });
    }

    {
        let w = win.as_weak();
        bridge.on_minimize_window(move || {
            if let Some(win) = w.upgrade() {
                window::set_minimized(&win, true);
            }
        });
    }

    {
        let w = win.as_weak();
        bridge.on_close_window(move || {
            if let Some(win) = w.upgrade() {
                win.invoke_flush_active_editors();
                window::hide_window(&win);
            }
        });
    }

    // —— 鼠标进出与停靠 ——
    {
        let w = win.as_weak();
        let dc = Rc::clone(&dock_ctrl);
        bridge.on_pointer_entered(move || {
            dc.cancel_collapse();
            if let Some(win) = w.upgrade() {
                let b = win.global::<Bridge>();
                let side = DockSide::from_str_val(&b.get_dock_side());
                if side != DockSide::None && b.get_is_collapsed() {
                    b.set_is_collapsed(false);
                    dock::apply_dock_state(&win, side, false);
                }
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let dc = Rc::clone(&dock_ctrl);
        bridge.on_pointer_exited(move || {
            if let Some(win) = w.upgrade() {
                dc.schedule_collapse(&win, &s, 400);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let dc = Rc::clone(&dock_ctrl);
        bridge.on_pointer_released(move || {
            if let Some(win) = w.upgrade() {
                if let Some(geom) = window::read_geometry(&win) {
                    s.set_window_geometry(geom);
                }
                dc.schedule_dock_check(&win, &s, 300);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        let dc = Rc::clone(&dock_ctrl);
        bridge.on_toggle_auto_hide(move || {
            let next = !s.read(|st| st.settings.auto_hide_enabled);
            s.set_auto_hide(next);
            if let Some(win) = w.upgrade() {
                let b = win.global::<Bridge>();
                b.set_show_more_menu(false);
                if !next {
                    dc.cancel_collapse();
                    let cur_side = DockSide::from_str_val(&b.get_dock_side());
                    b.set_dock_side("none".into());
                    b.set_is_collapsed(false);
                    if cur_side != DockSide::None {
                        dock::apply_dock_state(&win, cur_side, false);
                    }
                    t.borrow_mut().show("已关闭贴边自动隐藏", false);
                } else {
                    t.borrow_mut().show("已开启贴边自动隐藏", false);
                    dc.schedule_dock_check(&win, &s, 200);
                }
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    // —— 主题与分类 ——
    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_next_theme(move || {
            s.next_theme();
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_select_category(move |idx| {
            if let Some(win) = w.upgrade() {
                win.invoke_flush_active_editors();
                let b = win.global::<Bridge>();
                b.set_secret_error("".into());
                b.set_secret_text("".into());
                s.set_active(idx.max(0) as usize);
                v.borrow_mut().sync(&win, &s, true);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_move_category(move |idx, delta| {
            if idx >= 0 {
                s.move_category(idx as usize, delta);
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, false);
                }
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_open_tab_drawer(move |idx| {
            if let Some(win) = w.upgrade() {
                win.invoke_flush_active_editors();
                s.set_active(idx.max(0) as usize);
                v.borrow_mut().sync(&win, &s, true);
                let b = win.global::<Bridge>();
                b.set_show_more_menu(false);
                b.set_show_new_cat_drawer(false);
                b.set_editing_tab_index(idx);
                b.set_editing_tab_name(b.get_active_cat_name());
                b.set_editing_tab_theme(b.get_active_cat_theme());
                b.set_editing_tab_kind(b.get_active_cat_kind());
                b.set_show_edit_tab_drawer(true);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_save_tab_name(move |idx, name| {
            let trimmed = name.trim().to_string();
            if trimmed.is_empty() {
                t.borrow_mut().show("标签名称不能为空", false);
                return;
            }
            if idx >= 0 && s.rename_category(idx as usize, &trimmed) {
                if let Some(win) = w.upgrade() {
                    win.global::<Bridge>().set_show_edit_tab_drawer(false);
                    v.borrow_mut().sync(&win, &s, false);
                }
                t.borrow_mut()
                    .show(format!("已重命名为「{trimmed}」"), false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_select_tab_theme(move |idx, theme_idx| {
            if idx >= 0 && theme_idx >= 0 {
                s.set_category_theme(idx as usize, theme_idx as usize);
                if let Some(win) = w.upgrade() {
                    win.global::<Bridge>().set_editing_tab_theme(theme_idx);
                    v.borrow_mut().sync(&win, &s, false);
                }
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_reset_default_theme(move |idx| {
            if idx < 0 {
                return;
            }
            let default_idx = s.read(|st| {
                st.categories
                    .get(idx as usize)
                    .map(|c| match c.cat_type {
                        CategoryType::Secret => 6,
                        CategoryType::Timeline => 2,
                        _ => 4,
                    })
                    .unwrap_or(4)
            });
            s.set_category_theme(idx as usize, default_idx);
            if let Some(win) = w.upgrade() {
                win.global::<Bridge>()
                    .set_editing_tab_theme(default_idx as i32);
                v.borrow_mut().sync(&win, &s, false);
            }
            t.borrow_mut().show("已恢复默认主题配色", false);
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_create_category(move |kind| {
            s.create_category(CategoryType::from_key(&kind));
            if let Some(win) = w.upgrade() {
                win.global::<Bridge>().set_show_new_cat_drawer(false);
                v.borrow_mut().sync(&win, &s, true);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let t = Rc::clone(&toasts);
        bridge.on_request_delete_category(move || {
            let Some(win) = w.upgrade() else { return };
            let (kind, visible_count) =
                s.read(|st| (st.active().map(|c| c.cat_type), st.visible_count()));
            match kind {
                Some(CategoryType::Timeline) => {
                    t.borrow_mut()
                        .show("日程时间轴为唯一便签，只能隐藏标签，不能删除", false);
                }
                Some(CategoryType::Secret) => {
                    t.borrow_mut()
                        .show("私密备忘录为唯一便签，只能隐藏标签，不能删除", false);
                }
                Some(_) if visible_count <= 1 => {
                    t.borrow_mut().show("至少需要保留一个可见的便签分类", false);
                }
                Some(_) => {
                    win.global::<Bridge>().set_show_delete_confirm(true);
                }
                None => {}
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_confirm_delete_category(move || {
            let Some(win) = w.upgrade() else { return };
            win.global::<Bridge>().set_show_delete_confirm(false);
            let idx = s.read(|st| st.active_index);
            if s.delete_category(idx) {
                v.borrow_mut().sync(&win, &s, true);
                t.borrow_mut().show("分类已删除", true);
            } else {
                t.borrow_mut()
                    .show("无法删除：至少需要保留一个可见的便签分类", false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_toggle_timeline_tab(move || {
            let was_hidden = s.read(|st| {
                st.categories
                    .iter()
                    .find(|c| c.cat_type == CategoryType::Timeline)
                    .is_some_and(|c| c.is_hidden)
            });
            s.toggle_timeline_tab();
            let now_hidden = s.read(|st| {
                st.categories
                    .iter()
                    .find(|c| c.cat_type == CategoryType::Timeline)
                    .is_some_and(|c| c.is_hidden)
            });
            if let Some(win) = w.upgrade() {
                win.global::<Bridge>().set_show_new_cat_drawer(false);
                v.borrow_mut().sync(&win, &s, true);
            }
            if now_hidden == was_hidden {
                t.borrow_mut()
                    .show("至少需要保留一个可见的便签标签，无法隐藏", false);
            } else if was_hidden {
                t.borrow_mut().show("已恢复显示日程时间轴标签", false);
            } else {
                t.borrow_mut().show("已隐藏日程时间轴标签", false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_toggle_secret_tab(move || {
            let was_hidden = s.read(|st| {
                st.categories
                    .iter()
                    .find(|c| c.cat_type == CategoryType::Secret)
                    .is_none_or(|c| c.is_hidden)
            });
            s.toggle_secret_tab();
            let now_hidden = s.read(|st| {
                st.categories
                    .iter()
                    .find(|c| c.cat_type == CategoryType::Secret)
                    .is_none_or(|c| c.is_hidden)
            });
            if let Some(win) = w.upgrade() {
                win.global::<Bridge>().set_show_new_cat_drawer(false);
                v.borrow_mut().sync(&win, &s, true);
            }
            if now_hidden == was_hidden {
                t.borrow_mut()
                    .show("至少需要保留一个可见的便签标签，无法隐藏", false);
            } else if was_hidden {
                t.borrow_mut().show("已恢复显示私密备忘标签", false);
            } else {
                t.borrow_mut().show("已隐藏私密备忘标签", false);
            }
        });
    }

    // —— 待办操作 ——
    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_add_todo(move |text| {
            s.add_todo(&text);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_toggle_todo(move |id| {
            s.toggle_todo(&id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_delete_todo(move |id| {
            if s.delete_todo(&id) {
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, false);
                }
                t.borrow_mut().show("已删除待办", true);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_update_todo_text(move |id, text| {
            s.update_todo_text(&id, &text);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_toggle_todo_pin(move |id| {
            s.toggle_todo_pin(&id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_reorder_todo(move |from_id, to_id| {
            s.reorder_todo(&from_id, &to_id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_add_subtask(move |id| {
            s.add_subtask(&id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_toggle_subtask(move |id, st_id| {
            s.toggle_subtask(&id, &st_id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_delete_subtask(move |id, st_id| {
            s.delete_subtask(&id, &st_id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_update_subtask_text(move |id, st_id, text| {
            s.update_subtask_text(&id, &st_id, &text);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_toggle_subtasks_collapsed(move |id| {
            s.toggle_subtasks_collapsed(&id);
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_toggle_completed_collapsed(move || {
            s.toggle_completed_collapsed();
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_clear_completed(move || {
            if s.clear_completed() > 0 {
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, false);
                }
                t.borrow_mut().show("已清空已完成待办", true);
            }
        });
    }

    // —— 时间选择器 ——
    {
        let w = win.as_weak();
        bridge.on_open_time_picker(move |todo_id, due_iso| {
            let Some(win) = w.upgrade() else { return };
            let now = Local::now().naive_local();
            let b = win.global::<Bridge>();
            b.set_picker_todo_id(todo_id);
            let presets = presets_to_vm(datetime::picker_presets(now));
            b.set_picker_presets(ModelRc::new(VecModel::from(presets)));

            let year = now.year();
            let month = now.month();
            b.set_picker_year(year);
            b.set_picker_month(month as i32);
            let grid = month_grid_to_vm(datetime::month_grid(year, month, now));
            b.set_month_grid(ModelRc::new(VecModel::from(grid)));

            let date_str = if due_iso.len() >= 10 {
                due_iso[..10].to_string()
            } else {
                now.format("%Y-%m-%d").to_string()
            };
            let time_str = if due_iso.len() >= 16 {
                due_iso[11..16].to_string()
            } else {
                "18:00".to_string()
            };
            b.set_picker_selected_date(date_str.into());
            b.set_picker_selected_time(time_str.into());
            b.set_show_time_picker(true);
        });
    }

    {
        let w = win.as_weak();
        bridge.on_change_picker_month(move |delta| {
            let Some(win) = w.upgrade() else { return };
            let b = win.global::<Bridge>();
            let mut y = b.get_picker_year();
            let mut m = b.get_picker_month() + delta;
            if m > 12 {
                m = 1;
                y += 1;
            } else if m < 1 {
                m = 12;
                y -= 1;
            }
            b.set_picker_year(y);
            b.set_picker_month(m);
            let now = Local::now().naive_local();
            let grid = month_grid_to_vm(datetime::month_grid(y, m as u32, now));
            b.set_month_grid(ModelRc::new(VecModel::from(grid)));
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_set_todo_due(move |id, due_iso| {
            let due_opt = if due_iso.is_empty() {
                None
            } else {
                Some(due_iso.as_str())
            };
            s.set_todo_due(&id, due_opt);
            if let Some(win) = w.upgrade() {
                win.global::<Bridge>().set_show_time_picker(false);
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    // —— 时间轴 ——
    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_set_timeline_period(move |period| {
            s.set_timeline_period(period.into());
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_set_timeline_scope(move |scope| {
            s.set_timeline_scope(scope.into());
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, false);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_add_timeline_item(move |text, due_iso| {
            // 修复方案第 6.3 节：若当前时间轴 scope 指向具体待办分类，则加到该分类，否则加到第一个待办分类。
            let target_cat_id = s.read(|st| {
                let scope = st
                    .active()
                    .map(|c| c.timeline_scope.as_str())
                    .unwrap_or("all");
                if scope != "all" {
                    if let Some(c) = st
                        .categories
                        .iter()
                        .find(|c| c.cat_type == CategoryType::Todo && c.id == scope)
                    {
                        return Some(c.id.clone());
                    }
                }
                st.categories
                    .iter()
                    .find(|c| c.cat_type == CategoryType::Todo)
                    .map(|c| c.id.clone())
            });
            if let Some(cat_id) = target_cat_id {
                let due_opt = if due_iso.is_empty() {
                    None
                } else {
                    Some(due_iso.as_str())
                };
                s.add_timeline_item(&cat_id, &text, due_opt);
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, false);
                }
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_move_todo_to_category(move |todo_id, target_cat_id, cat_name| {
            if s.move_todo_to_category(&todo_id, &target_cat_id) {
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, false);
                }
                t.borrow_mut()
                    .show(format!("已移动到「{cat_name}」"), false);
            }
        });
    }

    // —— 备忘与格式化 ——
    let memo_debouncer = {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        Rc::new(Debouncer::new(
            Duration::from_millis(400),
            move |(cat_id, text): (String, String)| {
                if !cat_id.is_empty() && s.update_memo(&cat_id, text) {
                    if let Some(win) = w.upgrade() {
                        v.borrow_mut().sync(&win, &s, false);
                    }
                }
            },
        ))
    };

    {
        let d = Rc::clone(&memo_debouncer);
        bridge.on_update_memo(move |cat_id, text| {
            d.trigger((cat_id.into(), text.into()));
        });
    }

    {
        let d = Rc::clone(&memo_debouncer);
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_flush_memo(move |cat_id, text| {
            d.cancel();
            if !cat_id.is_empty() && s.update_memo(&cat_id, text.into()) {
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, false);
                }
            }
        });
    }

    bridge.on_apply_memo_format(|kind, text, cursor, anchor| {
        let s = text.as_str();
        let start = (cursor.max(0) as usize).min(s.len());
        let end = (anchor.max(0) as usize).min(s.len());
        let res = match kind.as_str() {
            "bold" => wrap_inline_selection(s, start, end, "**", "**"),
            "italic" => wrap_inline_selection(s, start, end, "*", "*"),
            "underline" => wrap_inline_selection(s, start, end, "++", "++"),
            "strike" => wrap_inline_selection(s, start, end, "~~", "~~"),
            "code" => wrap_inline_selection(s, start, end, "`", "`"),
            "heading" => apply_block_prefix(s, start, end, "## "),
            "list" => apply_block_prefix(s, start, end, "- "),
            "quote" => apply_block_prefix(s, start, end, "> "),
            _ => return text,
        };
        res.text.into()
    });

    bridge.on_apply_inline_format(|kind, text, cursor, anchor| {
        let s = text.as_str();
        let start = (cursor.max(0) as usize).min(s.len());
        let end = (anchor.max(0) as usize).min(s.len());
        let res = match kind.as_str() {
            "bold" => wrap_inline_selection(s, start, end, "**", "**"),
            "italic" => wrap_inline_selection(s, start, end, "*", "*"),
            "underline" => wrap_inline_selection(s, start, end, "++", "++"),
            "wavy" => wrap_inline_selection(s, start, end, "~", "~"),
            "strike" => wrap_inline_selection(s, start, end, "~~", "~~"),
            _ => return text,
        };
        res.text.into()
    });

    // —— 私密便签（KDF 放 worker 线程）——
    let last_pin_attempt = Rc::new(RefCell::new(String::new()));
    let run_unlock = {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        move |pin: String| {
            let job = match s.prepare_unlock(pin) {
                Ok(j) => j,
                Err(err) => {
                    if let Some(win) = w.upgrade() {
                        win.global::<Bridge>().set_secret_error(err.into());
                    }
                    return;
                }
            };
            let w2 = w.clone();
            let s2 = Arc::clone(&s);
            std::thread::spawn(move || {
                let outcome = job.run();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(win) = w2.upgrade() else { return };
                    let b = win.global::<Bridge>();
                    match s2.commit_unlock(outcome) {
                        Ok(plain) => {
                            b.set_secret_error("".into());
                            b.set_secret_text(plain.into());
                            b.set_secret_sync_token(b.get_secret_sync_token() + 1);
                            b.invoke_request_sync();
                        }
                        Err(err) => {
                            b.set_secret_error(err.into());
                        }
                    }
                });
            });
        }
    };

    let unlock_debouncer = {
        let last_attempt = Rc::clone(&last_pin_attempt);
        let run = run_unlock.clone();
        Rc::new(Debouncer::new(
            Duration::from_millis(400),
            move |pin: String| {
                let trimmed = pin.trim().to_string();
                if trimmed.chars().count() >= 4 && *last_attempt.borrow() != trimmed {
                    *last_attempt.borrow_mut() = trimmed.clone();
                    run(trimmed);
                }
            },
        ))
    };

    {
        let d = Rc::clone(&unlock_debouncer);
        bridge.on_pin_input_changed(move |val| {
            if val.trim().chars().count() >= 4 {
                d.trigger(val.into());
            }
        });
    }

    {
        let d = Rc::clone(&unlock_debouncer);
        let last_attempt = Rc::clone(&last_pin_attempt);
        bridge.on_submit_unlock(move |val| {
            d.cancel();
            let trimmed = val.trim().to_string();
            if !trimmed.is_empty() {
                *last_attempt.borrow_mut() = trimmed.clone();
                run_unlock(trimmed);
            }
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        bridge.on_setup_secret_pin(move |new_pin, _confirm| {
            let existing_memo =
                s.read(|st| st.active().map(|c| c.memo_text.clone()).unwrap_or_default());
            let job = match s.prepare_set_pin(new_pin.trim().to_string(), existing_memo, None) {
                Ok(j) => j,
                Err(err) => {
                    if let Some(win) = w.upgrade() {
                        win.global::<Bridge>().set_secret_error(err.into());
                    }
                    return;
                }
            };
            let w2 = w.clone();
            let s2 = Arc::clone(&s);
            std::thread::spawn(move || {
                let outcome = job.run();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(win) = w2.upgrade() else { return };
                    let b = win.global::<Bridge>();
                    match s2.commit_set_pin(outcome) {
                        Ok(()) => {
                            b.set_secret_error("".into());
                            b.invoke_request_sync();
                        }
                        Err(err) => {
                            b.set_secret_error(err.into());
                        }
                    }
                });
            });
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let last_attempt = Rc::clone(&last_pin_attempt);
        bridge.on_lock_secret(move || {
            last_attempt.borrow_mut().clear();
            s.lock_active_secret();
            if let Some(win) = w.upgrade() {
                let b = win.global::<Bridge>();
                b.set_secret_text("".into());
                b.set_secret_error("".into());
                v.borrow_mut().sync(&win, &s, true);
            }
        });
    }

    let save_secret_fn = {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let t = Rc::clone(&toasts);
        move |cat_id: String, text: String| {
            if cat_id.is_empty() {
                return;
            }
            let job = match s.prepare_secret_save(&cat_id, text) {
                Ok(j) => j,
                Err(err) => {
                    if let Some(win) = w.upgrade() {
                        win.global::<Bridge>()
                            .set_secret_error(format!("内容未能加密保存：{err}").into());
                    }
                    t.borrow_mut()
                        .show(format!("私密内容保存失败，请重新解锁后再试：{err}"), false);
                    return;
                }
            };
            let w2 = w.clone();
            let s2 = Arc::clone(&s);
            std::thread::spawn(move || {
                let outcome = job.run();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(win) = w2.upgrade() else { return };
                    let b = win.global::<Bridge>();
                    match s2.commit_secret_save(outcome) {
                        Ok(()) => {
                            b.set_secret_error("".into());
                        }
                        Err(err) => {
                            b.set_secret_error(format!("内容未能加密保存：{err}").into());
                            b.invoke_show_toast_msg(
                                format!("私密内容保存失败，请重新解锁后再试：{err}").into(),
                            );
                        }
                    }
                });
            });
        }
    };

    let secret_debouncer = {
        let f = save_secret_fn.clone();
        Rc::new(Debouncer::new(
            Duration::from_millis(600),
            move |(cat_id, text): (String, String)| f(cat_id, text),
        ))
    };

    {
        let d = Rc::clone(&secret_debouncer);
        bridge.on_update_secret_text(move |cat_id, text| {
            d.trigger((cat_id.into(), text.into()));
        });
    }

    {
        let d = Rc::clone(&secret_debouncer);
        bridge.on_flush_secret_text(move |cat_id, text| {
            d.cancel();
            save_secret_fn(cat_id.into(), text.into());
        });
    }

    // —— 撤销、导入、导出、重置、关闭浮层 ——
    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_undo(move || match s.undo() {
            Ok(()) => {
                if let Some(win) = w.upgrade() {
                    v.borrow_mut().sync(&win, &s, true);
                }
                t.borrow_mut().show("已撤销上一步操作", false);
            }
            Err(err) => {
                t.borrow_mut().show(err, false);
            }
        });
    }

    {
        let t = Rc::clone(&toasts);
        bridge.on_dismiss_toast(move |id| {
            t.borrow().dismiss(id);
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_trigger_toast_undo(move |id| {
            if t.borrow().take_undo(id) {
                match s.undo() {
                    Ok(()) => {
                        if let Some(win) = w.upgrade() {
                            v.borrow_mut().sync(&win, &s, true);
                        }
                    }
                    Err(err) => {
                        t.borrow_mut().show(err, false);
                    }
                }
            }
        });
    }

    let run_export_with_dialog = {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        move |include_secrets: bool| {
            let Some(path) = dialogs::pick_export_path() else {
                return;
            };
            let s2 = Arc::clone(&s);
            let w2 = w.clone();
            std::thread::spawn(move || {
                let res = s2
                    .export_backup(include_secrets)
                    .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()));
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(win) = w2.upgrade() else { return };
                    let b = win.global::<Bridge>();
                    match res {
                        Ok(()) => {
                            let msg = if include_secrets {
                                "备份已导出，其中含私密内容，请妥善保存。"
                            } else {
                                "备份已成功导出！（不含私密便签内容）"
                            };
                            b.invoke_show_toast_msg(msg.into());
                        }
                        Err(err) => {
                            b.invoke_show_toast_msg(format!("导出失败: {err}").into());
                        }
                    }
                });
            });
        }
    };

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let run_exp = run_export_with_dialog.clone();
        bridge.on_request_export(move || {
            let has_sealed = s.read(|st| st.categories.iter().any(|c| c.has_pin()));
            if !has_sealed {
                run_exp(false);
            } else if let Some(win) = w.upgrade() {
                let b = win.global::<Bridge>();
                b.set_include_secrets_in_export(false);
                b.set_show_export_confirm(true);
            }
        });
    }

    {
        let w = win.as_weak();
        bridge.on_confirm_export(move |include_secrets| {
            if let Some(win) = w.upgrade() {
                win.global::<Bridge>().set_show_export_confirm(false);
            }
            run_export_with_dialog(include_secrets);
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        bridge.on_trigger_import(move || {
            let Some(path) = dialogs::pick_import_path() else {
                return;
            };
            let w2 = w.clone();
            let s2 = Arc::clone(&s);
            std::thread::spawn(move || {
                let read_res = std::fs::read_to_string(&path).map_err(|e| e.to_string());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(win) = w2.upgrade() else { return };
                    let b = win.global::<Bridge>();
                    match read_res {
                        Ok(content) => match s2.import_backup(&content) {
                            Ok(()) => {
                                b.invoke_request_sync();
                                b.invoke_show_toast_msg("备份数据已成功恢复！".into());
                            }
                            Err(err) => {
                                b.invoke_show_toast_msg(format!("导入失败: {err}").into());
                            }
                        },
                        Err(err) => {
                            b.invoke_show_toast_msg(format!("导入失败: {err}").into());
                        }
                    }
                });
            });
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        let t = Rc::clone(&toasts);
        bridge.on_confirm_reset_seed(move || {
            if let Some(win) = w.upgrade() {
                let b = win.global::<Bridge>();
                b.set_show_reset_confirm(false);
                b.set_secret_text("".into());
                b.set_secret_error("".into());
                s.reset_to_seed();
                v.borrow_mut().sync(&win, &s, true);
                t.borrow_mut().show("已重置为初始数据", true);
            }
        });
    }

    {
        let w = win.as_weak();
        bridge.on_close_all_overlays(move || {
            if let Some(win) = w.upgrade() {
                let b = win.global::<Bridge>();
                b.set_show_new_cat_drawer(false);
                b.set_show_edit_tab_drawer(false);
                b.set_show_more_menu(false);
                b.set_show_delete_confirm(false);
                b.set_show_export_confirm(false);
                b.set_show_reset_confirm(false);
                b.set_show_time_picker(false);
                b.set_show_about_modal(false);
            }
        });
    }

    {
        let t = Rc::clone(&toasts);
        bridge.on_show_toast_msg(move |msg| {
            t.borrow_mut().show(msg.to_string(), false);
        });
    }

    {
        let w = win.as_weak();
        let s = Arc::clone(&store);
        let v = Rc::clone(&vm);
        bridge.on_request_sync(move || {
            if let Some(win) = w.upgrade() {
                v.borrow_mut().sync(&win, &s, true);
            }
        });
    }
}
