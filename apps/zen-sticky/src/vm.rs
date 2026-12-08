use crate::{
    Bridge, CategoryVm, DayCellVm, MainWindow, MemoBlockVm, PaletteVm, PresetVm, SubtaskVm, Theme,
    TimelineGroupVm, TimelineRowVm, ToastVm, TodoVm,
};
use chrono::{Local, NaiveDateTime};
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use zen_core::datetime::{self, DayCell, Preset};
use zen_core::markup::{self, Block};
use zen_core::models::{AppState, CategoryType, PaletteDef, TodoItem, PALETTES};
use zen_core::Store;

pub fn parse_hex_color(hex: &str) -> Color {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color::from_rgb_u8(r, g, b);
        }
    }
    Color::from_rgb_u8(139, 92, 246)
}

/// 解析待办标题：去掉标记符得到纯文本，若整条同样式则应用整行样式（G3 降级约定）。
fn format_todo_display(raw: &str) -> (String, markup::UniformStyle) {
    let spans = markup::parse_inline(raw);
    let uniform = markup::uniform_style(&spans);
    let display: String = spans.into_iter().map(|s| s.text).collect();
    (display, uniform)
}

fn to_subtask_vm(st: &zen_core::models::Subtask) -> SubtaskVm {
    let (display, style) = format_todo_display(&st.text);
    SubtaskVm {
        id: st.id.clone().into(),
        text: st.text.clone().into(),
        display_text: display.into(),
        is_bold: style.bold,
        is_italic: style.italic,
        is_strike: style.strike,
        is_underline: style.underline,
        is_wavy: style.wavy,
        completed: st.completed,
    }
}

fn to_todo_vm(item: &TodoItem, now: NaiveDateTime) -> TodoVm {
    let (display, style) = format_todo_display(&item.text);
    let due_iso = item.due_at.map(datetime::to_iso).unwrap_or_default();
    let due_label = item
        .due_at
        .map(|d| datetime::format_smart(d, now))
        .unwrap_or_default();
    let is_overdue = !item.completed && item.due_at.is_some_and(|d| d < now);
    let subtasks: Vec<SubtaskVm> = item.subtasks.iter().map(to_subtask_vm).collect();
    let subtasks_done = item.subtasks_done() as i32;
    let subtasks_total = item.subtasks.len() as i32;

    TodoVm {
        id: item.id.clone().into(),
        text: item.text.clone().into(),
        display_text: display.into(),
        is_bold: style.bold,
        is_italic: style.italic,
        is_strike: style.strike,
        is_underline: style.underline,
        is_wavy: style.wavy,
        completed: item.completed,
        is_pinned: item.is_pinned,
        due_iso: due_iso.into(),
        due_label: due_label.into(),
        is_overdue,
        subtasks: ModelRc::new(VecModel::from(subtasks)),
        subtasks_collapsed: item.subtasks_collapsed,
        subtasks_done,
        subtasks_total,
    }
}

pub fn build_memo_blocks(raw: &str) -> Vec<MemoBlockVm> {
    let mut out = Vec::new();
    for block in markup::parse_memo(raw) {
        match block {
            Block::Heading(level, spans) => {
                let text: String = spans.into_iter().map(|s| s.text).collect();
                let kind = match level {
                    1 => "h1",
                    2 => "h2",
                    _ => "h3",
                };
                out.push(MemoBlockVm {
                    kind: kind.into(),
                    text: text.into(),
                    prefix: SharedString::default(),
                });
            }
            Block::Quote(spans) => {
                let text: String = spans.into_iter().map(|s| s.text).collect();
                out.push(MemoBlockVm {
                    kind: "quote".into(),
                    text: text.into(),
                    prefix: SharedString::default(),
                });
            }
            Block::Hr => out.push(MemoBlockVm {
                kind: "hr".into(),
                text: SharedString::default(),
                prefix: SharedString::default(),
            }),
            Block::Ul(items) => {
                for spans in items {
                    let text: String = spans.into_iter().map(|s| s.text).collect();
                    out.push(MemoBlockVm {
                        kind: "ul".into(),
                        text: text.into(),
                        prefix: "•".into(),
                    });
                }
            }
            Block::Ol(items) => {
                for (i, spans) in items.into_iter().enumerate() {
                    let text: String = spans.into_iter().map(|s| s.text).collect();
                    out.push(MemoBlockVm {
                        kind: "ol".into(),
                        text: text.into(),
                        prefix: format!("{}.", i + 1).into(),
                    });
                }
            }
            Block::Text(spans) => {
                let text: String = spans.into_iter().map(|s| s.text).collect();
                out.push(MemoBlockVm {
                    kind: "text".into(),
                    text: text.into(),
                    prefix: SharedString::default(),
                });
            }
        }
    }
    out
}

pub fn presets_to_vm(presets: Vec<Preset>) -> Vec<PresetVm> {
    presets
        .into_iter()
        .map(|p| PresetVm {
            label: p.label.into(),
            due_iso: p.due.map(datetime::to_iso).unwrap_or_default().into(),
            color: parse_hex_color(p.color),
        })
        .collect()
}

pub fn month_grid_to_vm(cells: Vec<DayCell>) -> Vec<DayCellVm> {
    cells
        .into_iter()
        .map(|c| DayCellVm {
            date: c.date.format("%Y-%m-%d").to_string().into(),
            day: c.day as i32,
            in_month: c.in_month,
            is_today: c.is_today,
            is_weekend: c.is_weekend,
        })
        .collect()
}

/// 按 id 对 `VecModel` 做增量比对：相同内容跳过、变更原位 `set_row_data`、新增插入、多余删除。
fn sync_vec_model<T: Clone + PartialEq + 'static>(model: &Rc<VecModel<T>>, next: Vec<T>) {
    let cur_len = model.row_count();
    let new_len = next.len();
    let common = cur_len.min(new_len);
    for (i, item) in next.iter().take(common).enumerate() {
        if let Some(existing) = model.row_data(i) {
            if &existing != item {
                model.set_row_data(i, item.clone());
            }
        }
    }
    if new_len > cur_len {
        for item in next.into_iter().skip(cur_len) {
            model.push(item);
        }
    } else if cur_len > new_len {
        for i in (new_len..cur_len).rev() {
            model.remove(i);
        }
    }
}

pub struct ViewModel {
    pub categories: Rc<VecModel<CategoryVm>>,
    pub todo_categories: Rc<VecModel<CategoryVm>>,
    pub active_todos: Rc<VecModel<TodoVm>>,
    pub completed_todos: Rc<VecModel<TodoVm>>,
    pub timeline_groups: Rc<VecModel<TimelineGroupVm>>,
    pub memo_blocks: Rc<VecModel<MemoBlockVm>>,
    pub toasts: Rc<VecModel<ToastVm>>,
    last_synced_cat_id: String,
    last_synced_memo: String,
}

impl ViewModel {
    pub fn init(win: &MainWindow) -> Self {
        let bridge = win.global::<Bridge>();
        let palettes: Vec<PaletteVm> = PALETTES.iter().map(palette_to_vm).collect();
        bridge.set_palettes(ModelRc::new(VecModel::from(palettes)));

        let categories = Rc::new(VecModel::default());
        let todo_categories = Rc::new(VecModel::default());
        let active_todos = Rc::new(VecModel::default());
        let completed_todos = Rc::new(VecModel::default());
        let timeline_groups = Rc::new(VecModel::default());
        let memo_blocks = Rc::new(VecModel::default());
        let toasts = Rc::new(VecModel::default());

        bridge.set_categories(ModelRc::from(categories.clone()));
        bridge.set_todo_categories(ModelRc::from(todo_categories.clone()));
        bridge.set_active_todos(ModelRc::from(active_todos.clone()));
        bridge.set_completed_todos(ModelRc::from(completed_todos.clone()));
        bridge.set_timeline_groups(ModelRc::from(timeline_groups.clone()));
        bridge.set_memo_blocks(ModelRc::from(memo_blocks.clone()));
        bridge.set_toasts(ModelRc::from(toasts.clone()));

        Self {
            categories,
            todo_categories,
            active_todos,
            completed_todos,
            timeline_groups,
            memo_blocks,
            toasts,
            last_synced_cat_id: String::new(),
            last_synced_memo: String::new(),
        }
    }

    /// 同步 Store 状态到 Slint 模型；`force_editor_sync` 为 true 时（切换分类/撤销/导入/重置）强制刷新编辑器文本。
    pub fn sync(&mut self, win: &MainWindow, store: &Store, force_editor_sync: bool) {
        let now = Local::now().naive_local();
        let snap = store.ipc_snapshot();
        self.sync_from_state(win, &snap, store, now, force_editor_sync);
    }

    pub fn sync_from_state(
        &mut self,
        win: &MainWindow,
        snap: &AppState,
        store: &Store,
        now: NaiveDateTime,
        force_editor_sync: bool,
    ) {
        let bridge = win.global::<Bridge>();
        let theme = win.global::<Theme>();

        let cat_vms: Vec<CategoryVm> = snap.categories.iter().map(category_to_vm).collect();
        let todo_cat_vms: Vec<CategoryVm> = cat_vms
            .iter()
            .filter(|c| c.kind == "todo")
            .cloned()
            .collect();
        sync_vec_model(&self.categories, cat_vms);
        sync_vec_model(&self.todo_categories, todo_cat_vms);

        bridge.set_active_index(snap.active_index as i32);
        bridge.set_is_pinned(snap.is_pinned);
        bridge.set_auto_hide_enabled(snap.settings.auto_hide_enabled);
        bridge.set_has_sealed_secret(snap.categories.iter().any(|c| c.pin_is_set));
        bridge.set_is_timeline_hidden(
            snap.categories
                .iter()
                .find(|c| c.cat_type == CategoryType::Timeline)
                .is_some_and(|c| c.is_hidden),
        );
        bridge.set_is_secret_hidden(
            snap.categories
                .iter()
                .find(|c| c.cat_type == CategoryType::Secret)
                .is_none_or(|c| c.is_hidden),
        );

        let Some(cat) = snap.categories.get(snap.active_index) else {
            return;
        };

        let cat_changed = self.last_synced_cat_id != cat.id;
        self.last_synced_cat_id = cat.id.clone();

        bridge.set_active_cat_id(cat.id.clone().into());
        bridge.set_active_cat_kind(cat.cat_type.key().into());
        bridge.set_active_cat_name(cat.name.clone().into());
        bridge.set_active_cat_theme(cat.theme_index as i32);

        // 同步主题 CSS 变量
        let p = cat.palette();
        theme.set_bg_app(parse_hex_color(p.bg));
        theme.set_border_color(parse_hex_color(p.border));
        theme.set_text_main(parse_hex_color(p.text));
        theme.set_tab_accent(parse_hex_color(p.tab_color));
        theme.set_is_dark(p.is_dark);

        // 底栏统计
        let stats = match cat.cat_type {
            CategoryType::Todo => {
                let total = cat.todo_items.len();
                let done = cat
                    .todo_items
                    .iter()
                    .filter(|i| i.completed)
                    .length_compat();
                format!("{done}/{total} 完成 · 拖拽排序 · 点击拆解")
            }
            CategoryType::Normal => {
                format!("{} 字符 · Markdown 记事", cat.memo_text.chars().count())
            }
            CategoryType::Secret => {
                if cat.is_unlocked {
                    "🔓 已解锁安全便签".to_string()
                } else {
                    "🔒 私密加密保护中".to_string()
                }
            }
            CategoryType::Timeline => "Zen Sticky".to_string(),
        };
        bridge.set_footer_stats(stats.into());

        // 按分类类型同步视图数据
        match cat.cat_type {
            CategoryType::Todo => {
                let active: Vec<TodoVm> = cat
                    .todo_items
                    .iter()
                    .filter(|i| !i.completed)
                    .map(|i| to_todo_vm(i, now))
                    .collect();
                let completed: Vec<TodoVm> = cat
                    .todo_items
                    .iter()
                    .filter(|i| i.completed)
                    .map(|i| to_todo_vm(i, now))
                    .collect();
                sync_vec_model(&self.active_todos, active);
                sync_vec_model(&self.completed_todos, completed);
                bridge.set_is_completed_collapsed(cat.is_completed_collapsed);
            }
            CategoryType::Timeline => {
                bridge.set_timeline_period(cat.timeline_period.clone().into());
                bridge.set_timeline_scope(cat.timeline_scope.clone().into());
                let groups = store.timeline_groups(now);
                let g_vms: Vec<TimelineGroupVm> = groups
                    .into_iter()
                    .map(|g| TimelineGroupVm {
                        id: g.id.into(),
                        title: g.title.into(),
                        rows: ModelRc::new(VecModel::from(
                            g.rows
                                .into_iter()
                                .map(|r| TimelineRowVm {
                                    id: r.id.into(),
                                    cat_id: r.cat_id.into(),
                                    cat_name: r.cat_name.into(),
                                    display_text: markup::strip_markers(&r.text).into(),
                                    text: r.text.into(),
                                    due_iso: r.due_at.unwrap_or_default().into(),
                                    due_label: r.due_label.into(),
                                    completed: r.completed,
                                    is_overdue: r.is_overdue,
                                })
                                .collect::<Vec<_>>(),
                        )),
                    })
                    .collect();
                sync_vec_model(&self.timeline_groups, g_vms);
            }
            CategoryType::Normal => {
                let blocks = build_memo_blocks(&cat.memo_text);
                sync_vec_model(&self.memo_blocks, blocks);
                if cat_changed || force_editor_sync {
                    self.last_synced_memo = cat.memo_text.clone();
                    bridge.set_memo_text(cat.memo_text.clone().into());
                    bridge.set_memo_sync_token(bridge.get_memo_sync_token() + 1);
                }
            }
            CategoryType::Secret => {
                bridge.set_secret_has_pin(cat.pin_is_set);
                bridge.set_secret_is_unlocked(cat.is_unlocked);
                if !cat.is_unlocked {
                    if !bridge.get_secret_text().is_empty() {
                        bridge.set_secret_text("".into());
                        bridge.set_secret_sync_token(bridge.get_secret_sync_token() + 1);
                    }
                } else if cat_changed || force_editor_sync {
                    if let Ok(plain) = store.secret_text() {
                        bridge.set_secret_text(plain.into());
                        bridge.set_secret_sync_token(bridge.get_secret_sync_token() + 1);
                    }
                }
            }
        }
    }
}

trait IteratorCountCompat {
    fn length_compat(self) -> usize;
}
impl<I: Iterator> IteratorCountCompat for I {
    fn length_compat(self) -> usize {
        self.count()
    }
}

fn palette_to_vm(p: &PaletteDef) -> PaletteVm {
    PaletteVm {
        id: p.id.into(),
        name: p.name.into(),
        tab_color: parse_hex_color(p.tab_color),
        bg: parse_hex_color(p.bg),
        border: parse_hex_color(p.border),
        text: parse_hex_color(p.text),
        is_dark: p.is_dark,
    }
}

fn category_to_vm(cat: &zen_core::models::Category) -> CategoryVm {
    let p = cat.palette();
    let short = zen_core::models::tab_short_name(&cat.name);
    let pending = if cat.cat_type == CategoryType::Todo {
        cat.pending_count() as i32
    } else {
        0
    };
    CategoryVm {
        id: cat.id.clone().into(),
        kind: cat.cat_type.key().into(),
        name: cat.name.clone().into(),
        short_name: short.into(),
        theme_index: cat.theme_index as i32,
        tab_color: parse_hex_color(p.tab_color),
        is_hidden: cat.is_hidden,
        pending_count: pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_display_strips_inline_markers_and_detects_uniform_bold() {
        let (disp, style) = format_todo_display("**加粗待办**");
        assert_eq!(disp, "加粗待办");
        assert!(style.bold);

        let (disp2, style2) = format_todo_display("向**部门主管**汇报");
        assert_eq!(disp2, "向部门主管汇报");
        assert!(!style2.bold);
    }

    #[test]
    fn incremental_vec_model_sync_updates_in_place() {
        let model = Rc::new(VecModel::from(vec![10, 20, 30]));
        sync_vec_model(&model, vec![10, 99, 30, 40]);
        assert_eq!(model.row_count(), 4);
        assert_eq!(model.row_data(1), Some(99));
        assert_eq!(model.row_data(3), Some(40));

        sync_vec_model(&model, vec![10]);
        assert_eq!(model.row_count(), 1);
        assert_eq!(model.row_data(0), Some(10));
    }
}
