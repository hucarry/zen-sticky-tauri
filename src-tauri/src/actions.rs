//! 状态变更。纯函数业务逻辑库。

use crate::datetime::{classify, Bounds, Bucket, Period};
use crate::models::{new_id, AppState, Category, CategoryType, Subtask, TodoItem};
use chrono::NaiveDateTime;

pub fn locate(state: &AppState, id: &str) -> Option<(usize, usize)> {
    state.categories.iter().enumerate().find_map(|(ci, cat)| {
        cat.todo_items
            .iter()
            .position(|i| i.id == id)
            .map(|ii| (ci, ii))
    })
}

pub fn find<'a>(state: &'a AppState, id: &str) -> Option<&'a TodoItem> {
    let (c, i) = locate(state, id)?;
    Some(&state.categories[c].todo_items[i])
}

pub fn find_mut<'a>(state: &'a mut AppState, id: &str) -> Option<&'a mut TodoItem> {
    let (c, i) = locate(state, id)?;
    Some(&mut state.categories[c].todo_items[i])
}

fn active_todo_cat(state: &mut AppState) -> Option<&mut Category> {
    let idx = state.active_index;
    let cat = state.categories.get_mut(idx)?;
    if cat.cat_type == CategoryType::Todo {
        Some(cat)
    } else {
        None
    }
}

pub fn add_todo(state: &mut AppState, text: &str, now: NaiveDateTime) -> Option<String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return None;
    }
    let due = now.date().and_hms_opt(18, 0, 0);
    let cat = active_todo_cat(state)?;
    let item = TodoItem::new(text, due);
    let id = item.id.clone();
    cat.todo_items.push(item);
    Some(id)
}

pub fn toggle_todo(state: &mut AppState, id: &str) -> bool {
    match find_mut(state, id) {
        Some(item) => {
            item.completed = !item.completed;
            if item.completed {
                for st in &mut item.subtasks {
                    st.completed = true;
                }
            }
            true
        }
        None => false,
    }
}

pub fn delete_todo(state: &mut AppState, id: &str) -> Option<TodoItem> {
    let (c, i) = locate(state, id)?;
    Some(state.categories[c].todo_items.remove(i))
}

pub fn set_text(state: &mut AppState, id: &str, text: &str) -> bool {
    let text = text.trim().to_string();
    if text.is_empty() {
        return delete_todo(state, id).is_some();
    }
    match find_mut(state, id) {
        Some(item) => {
            item.text = text;
            true
        }
        None => false,
    }
}

pub fn set_due(state: &mut AppState, id: &str, due: Option<NaiveDateTime>) -> bool {
    match find_mut(state, id) {
        Some(item) => {
            item.due_at = due;
            true
        }
        None => false,
    }
}

pub fn toggle_pinned(state: &mut AppState, id: &str) -> bool {
    let Some((c, i)) = locate(state, id) else {
        return false;
    };
    let list = &mut state.categories[c].todo_items;
    let will_pin = !list[i].is_pinned;
    list[i].is_pinned = will_pin;

    if will_pin {
        let item = list.remove(i);
        list.insert(0, item);
    }
    true
}

pub fn move_todo(state: &mut AppState, id: &str, delta: i32) -> bool {
    let Some((c, i)) = locate(state, id) else {
        return false;
    };
    let list = &mut state.categories[c].todo_items;
    let target = i as i32 + delta;
    if target < 0 || target as usize >= list.len() {
        return false;
    }
    let item = list.remove(i);
    list.insert(target as usize, item);
    true
}

pub fn reorder_todo(state: &mut AppState, from: &str, to: &str) -> bool {
    let Some((cf, i)) = locate(state, from) else {
        return false;
    };
    let Some((ct, j)) = locate(state, to) else {
        return false;
    };
    if cf != ct || i == j {
        return false;
    }
    let list = &mut state.categories[cf].todo_items;
    let item = list.remove(i);
    list.insert(j, item);
    true
}

pub fn move_todo_to_category(state: &mut AppState, todo_id: &str, target_cat_id: &str) -> bool {
    let Some((src_cat_idx, item_idx)) = locate(state, todo_id) else {
        return false;
    };
    let Some(target_cat_idx) = state.categories.iter().position(|c| c.id == target_cat_id) else {
        return false;
    };
    if src_cat_idx == target_cat_idx {
        return false;
    }
    let item = state.categories[src_cat_idx].todo_items.remove(item_idx);
    state.categories[target_cat_idx].todo_items.push(item);
    true
}

pub fn clear_completed(state: &mut AppState) -> usize {
    let Some(cat) = active_todo_cat(state) else {
        return 0;
    };
    let before = cat.todo_items.len();
    cat.todo_items.retain(|i| !i.completed);
    before - cat.todo_items.len()
}

pub fn toggle_completed_section(state: &mut AppState) -> bool {
    let idx = state.active_index;
    match state.categories.get_mut(idx) {
        Some(cat) => {
            cat.is_completed_collapsed = !cat.is_completed_collapsed;
            true
        }
        None => false,
    }
}

pub fn toggle_subtasks_collapsed(state: &mut AppState, id: &str) -> bool {
    match find_mut(state, id) {
        Some(item) => {
            item.subtasks_collapsed = !item.subtasks_collapsed;
            true
        }
        None => false,
    }
}

pub fn add_subtask(state: &mut AppState, id: &str) -> Option<String> {
    let item = find_mut(state, id)?;
    let st = Subtask {
        id: new_id("st"),
        text: "子任务步骤".to_string(),
        completed: false,
    };
    let st_id = st.id.clone();
    item.subtasks_collapsed = false;
    item.subtasks.push(st);
    Some(st_id)
}

pub fn toggle_subtask(state: &mut AppState, id: &str, st_id: &str) -> bool {
    let Some(item) = find_mut(state, id) else {
        return false;
    };
    let Some(st) = item.subtasks.iter_mut().find(|s| s.id == st_id) else {
        return false;
    };
    st.completed = !st.completed;
    true
}

pub fn delete_subtask(state: &mut AppState, id: &str, st_id: &str) -> bool {
    match find_mut(state, id) {
        Some(item) => {
            let before = item.subtasks.len();
            item.subtasks.retain(|s| s.id != st_id);
            before != item.subtasks.len()
        }
        None => false,
    }
}

pub fn set_subtask_text(state: &mut AppState, id: &str, st_id: &str, text: &str) -> bool {
    let text = text.trim().to_string();
    if text.is_empty() {
        return delete_subtask(state, id, st_id);
    }
    match find_mut(state, id) {
        Some(item) => match item.subtasks.iter_mut().find(|s| s.id == st_id) {
            Some(st) => {
                st.text = text;
                true
            }
            None => false,
        },
        None => false,
    }
}

pub fn move_category(state: &mut AppState, idx: usize, delta: i32) -> Option<usize> {
    let target = idx as i32 + delta;
    if idx >= state.categories.len() || target < 0 || target as usize >= state.categories.len() {
        return None;
    }
    let target = target as usize;
    let cat = state.categories.remove(idx);
    state.categories.insert(target, cat);
    if state.active_index == idx {
        state.active_index = target;
    } else if state.active_index == target {
        state.active_index = idx;
    }
    Some(target)
}

pub fn delete_category(state: &mut AppState, idx: usize) -> Option<Category> {
    if state.categories.len() <= 1 || idx >= state.categories.len() {
        return None;
    }
    // 唯一分类（私密备忘录、日程时间轴）禁止删除，只能隐藏/显示标签
    if state.categories[idx].cat_type.is_unique() {
        return None;
    }
    let removed = state.categories.remove(idx);
    state.clamp_active();
    Some(removed)
}

pub fn toggle_timeline_visibility(state: &mut AppState) -> bool {
    if let Some(idx) = state
        .categories
        .iter()
        .position(|c| c.cat_type == CategoryType::Timeline)
    {
        let new_hidden = !state.categories[idx].is_hidden;
        state.categories[idx].is_hidden = new_hidden;
        if new_hidden {
            if state.active_index == idx {
                if let Some(first_visible) = state.categories.iter().position(|c| !c.is_hidden) {
                    state.active_index = first_visible;
                }
            }
        } else {
            state.active_index = idx;
        }
        !new_hidden
    } else {
        let mut cat = Category::new(
            CategoryType::Timeline,
            CategoryType::Timeline.default_name(),
            default_theme(CategoryType::Timeline),
        );
        cat.is_hidden = false;
        state.categories.push(cat);
        state.active_index = state.categories.len() - 1;
        true
    }
}

pub fn toggle_secret_visibility(state: &mut AppState) -> bool {
    if let Some(idx) = state
        .categories
        .iter()
        .position(|c| c.cat_type == CategoryType::Secret)
    {
        let new_hidden = !state.categories[idx].is_hidden;
        state.categories[idx].is_hidden = new_hidden;
        if new_hidden {
            state.categories[idx].lock();
            if state.active_index == idx {
                if let Some(first_visible) = state.categories.iter().position(|c| !c.is_hidden) {
                    state.active_index = first_visible;
                }
            }
        } else {
            state.active_index = idx;
        }
        !new_hidden
    } else {
        let mut cat = Category::new(
            CategoryType::Secret,
            CategoryType::Secret.default_name(),
            default_theme(CategoryType::Secret),
        );
        cat.is_hidden = false;
        state.categories.push(cat);
        state.active_index = state.categories.len() - 1;
        true
    }
}

fn default_theme(kind: CategoryType) -> usize {
    match kind {
        CategoryType::Secret => 6,
        CategoryType::Timeline => 2,
        _ => crate::models::DEFAULT_THEME_INDEX,
    }
}

pub fn create_category(state: &mut AppState, kind: CategoryType) -> Option<usize> {
    if kind.is_unique() && state.has_type(kind) {
        return None;
    }
    let cat = Category::new(kind, kind.default_name(), default_theme(kind));
    state.categories.push(cat);
    state.active_index = state.categories.len() - 1;
    Some(state.active_index)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineEntry {
    pub cat: usize,
    pub item: usize,
    pub bucket: Bucket,
}

pub fn timeline_entries(
    state: &AppState,
    now: NaiveDateTime,
    scope: &str,
    period: Period,
) -> Vec<TimelineEntry> {
    let bounds = Bounds::new(now);
    let mut out = Vec::new();
    for (ci, cat) in state.categories.iter().enumerate() {
        if cat.cat_type != CategoryType::Todo {
            continue;
        }
        if scope != "all" && cat.id != scope {
            continue;
        }
        for (ii, item) in cat.todo_items.iter().enumerate() {
            if !period.matches(item.due_at, &bounds) {
                continue;
            }
            out.push(TimelineEntry {
                cat: ci,
                item: ii,
                bucket: classify(item.due_at, item.completed, now),
            });
        }
    }
    out.sort_by_key(|e| {
        let item = &state.categories[e.cat].todo_items[e.item];
        (
            item.completed,
            e.bucket.order(),
            item.due_at.is_none(),
            item.due_at.unwrap_or(NaiveDateTime::MIN),
        )
    });
    out
}

pub fn add_timeline_item(
    state: &mut AppState,
    cat_id: &str,
    text: &str,
    due: Option<NaiveDateTime>,
) -> Option<String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return None;
    }
    let cat = state
        .categories
        .iter_mut()
        .find(|c| c.id == cat_id && c.cat_type == CategoryType::Todo)?;
    let item = TodoItem::new(text, due);
    let id = item.id.clone();
    cat.todo_items.insert(0, item);
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datetime::parse_flexible;

    fn now() -> NaiveDateTime {
        parse_flexible("2026-08-21T09:00").expect("固定测试时间")
    }

    fn fixture() -> AppState {
        let mut work = Category::new(CategoryType::Todo, "工作", 4);
        work.id = "c-work".to_string();
        work.todo_items = vec![
            TodoItem::new("a", parse_flexible("2026-08-21T18:00")),
            TodoItem::new("b", parse_flexible("2026-08-22T09:00")),
            TodoItem::new("c", None),
        ];
        for (i, item) in work.todo_items.iter_mut().enumerate() {
            item.id = format!("t{i}");
        }
        let mut life = Category::new(CategoryType::Todo, "生活", 1);
        life.id = "c-life".to_string();
        life.todo_items = vec![TodoItem::new("d", parse_flexible("2026-08-19T10:00"))];
        life.todo_items[0].id = "t3".to_string();

        let mut tl = Category::new(CategoryType::Timeline, "时间轴", 2);
        tl.id = "c-tl".to_string();

        let mut secret = Category::new(CategoryType::Secret, "私密", 6);
        secret.id = "c-secret".to_string();
        secret.todo_items = vec![TodoItem::new(
            "机密日程",
            parse_flexible("2026-08-21T20:00"),
        )];
        secret.todo_items[0].id = "t-secret".to_string();

        AppState {
            categories: vec![work, life, tl, secret],
            active_index: 0,
            ..AppState::default()
        }
    }

    #[test]
    fn new_todo_lands_on_today_18_not_a_relative_word() {
        let mut s = fixture();
        let id = add_todo(&mut s, "  新任务  ", now()).expect("待办分类应能新建");
        let item = find(&s, &id).expect("刚建的条目应能找到");
        assert_eq!(item.text, "新任务");
        assert_eq!(item.due_at, parse_flexible("2026-08-21T18:00"));
        s.active_index = 2;
        assert!(add_todo(&mut s, "x", now()).is_none());
        assert!(add_todo(&mut s, "   ", now()).is_none());
    }

    #[test]
    fn completing_an_item_cascades_to_subtasks_from_any_view() {
        let mut s = fixture();
        add_subtask(&mut s, "t0").expect("应能拆子任务");
        add_subtask(&mut s, "t0").expect("应能拆第二条");
        assert!(toggle_todo(&mut s, "t0"));
        let item = find(&s, "t0").unwrap();
        assert!(item.completed);
        assert!(item.subtasks.iter().all(|st| st.completed));
        assert!(!item.subtasks_collapsed);
    }

    #[test]
    fn reorder_moves_instead_of_swapping() {
        let mut s = fixture();
        assert!(reorder_todo(&mut s, "t0", "t2"));
        let ids: Vec<&str> = s.categories[0]
            .todo_items
            .iter()
            .map(|i| i.id.as_str())
            .collect();
        assert_eq!(ids, vec!["t1", "t2", "t0"]);
        assert!(!reorder_todo(&mut s, "t0", "t3"));
        assert!(!reorder_todo(&mut s, "t0", "t0"));
    }

    #[test]
    fn move_todo_respects_the_list_edges() {
        let mut s = fixture();
        assert!(!move_todo(&mut s, "t0", -1));
        assert!(move_todo(&mut s, "t0", 1));
        let ids: Vec<&str> = s.categories[0]
            .todo_items
            .iter()
            .map(|i| i.id.as_str())
            .collect();
        assert_eq!(ids, vec!["t1", "t0", "t2"]);
        assert!(!move_todo(&mut s, "t2", 1));
    }

    #[test]
    fn the_timeline_never_shows_secret_category_items() {
        let s = fixture();
        let entries = timeline_entries(&s, now(), "all", Period::All);
        let ids: Vec<&str> = entries
            .iter()
            .map(|e| s.categories[e.cat].todo_items[e.item].id.as_str())
            .collect();
        assert!(!ids.contains(&"t-secret"));
        assert_eq!(ids.len(), 4);
        assert_eq!(ids[0], "t3");
        assert_eq!(ids[3], "t2");
        assert_eq!(entries[0].bucket, Bucket::Overdue);
        assert_eq!(entries[3].bucket, Bucket::Someday);
    }

    #[test]
    fn timeline_scope_and_period_filters_compose() {
        let s = fixture();
        let only_work = timeline_entries(&s, now(), "c-work", Period::All);
        assert_eq!(only_work.len(), 3);
        let today = timeline_entries(&s, now(), "all", Period::Day);
        assert_eq!(today.len(), 2);
        let someday = timeline_entries(&s, now(), "all", Period::Someday);
        assert_eq!(someday.len(), 1);
        assert_eq!(
            s.categories[someday[0].cat].todo_items[someday[0].item].id,
            "t2"
        );
    }

    #[test]
    fn completed_items_sink_below_pending_ones() {
        let mut s = fixture();
        assert!(toggle_todo(&mut s, "t3"));
        let entries = timeline_entries(&s, now(), "all", Period::All);
        let ids: Vec<&str> = entries
            .iter()
            .map(|e| s.categories[e.cat].todo_items[e.item].id.as_str())
            .collect();
        assert_eq!(ids.last(), Some(&"t3"));
    }

    #[test]
    fn unique_categories_cannot_be_deleted() {
        let mut s = fixture();
        // s.categories[2] 是时间线，s.categories[3] 是私密备忘
        assert!(delete_category(&mut s, 2).is_none());
        assert!(delete_category(&mut s, 3).is_none());
        assert_eq!(s.categories.len(), 4);
    }

    #[test]
    fn timeline_category_visibility_toggles() {
        let mut s = fixture();
        s.active_index = 2;
        // 隐藏
        assert!(!toggle_timeline_visibility(&mut s));
        assert!(s.categories[2].is_hidden);
        assert_eq!(s.active_index, 0);

        // 显示
        assert!(toggle_timeline_visibility(&mut s));
        assert!(!s.categories[2].is_hidden);
        assert_eq!(s.active_index, 2);
    }

    #[test]
    fn secret_category_visibility_toggles_and_locks() {
        let mut s = fixture();
        s.active_index = 3;
        s.categories[3].unlocked_text = Some("secret content".to_string());
        // 隐藏
        assert!(!toggle_secret_visibility(&mut s));
        assert!(s.categories[3].is_hidden);
        assert!(s.categories[3].unlocked_text.is_none());
        assert_eq!(s.active_index, 0); // 自动切到第一个可见分类

        // 重新显示
        assert!(toggle_secret_visibility(&mut s));
        assert!(!s.categories[3].is_hidden);
        assert_eq!(s.active_index, 3); // 自动激活私密分类
    }

    #[test]
    fn the_last_category_cannot_be_deleted() {
        let mut s = AppState {
            categories: vec![
                Category::new(CategoryType::Todo, "待办1", 0),
                Category::new(CategoryType::Todo, "待办2", 1),
            ],
            active_index: 0,
            ..AppState::default()
        };
        assert!(delete_category(&mut s, 0).is_some());
        assert_eq!(s.categories.len(), 1);
        assert!(delete_category(&mut s, 0).is_none());
        assert_eq!(s.active_index, 0);
    }

    #[test]
    fn moving_a_category_carries_the_active_selection() {
        let mut s = fixture();
        s.active_index = 0;
        assert_eq!(move_category(&mut s, 0, 1), Some(1));
        assert_eq!(s.active_index, 1);
        assert_eq!(s.categories[1].id, "c-work");
        assert!(move_category(&mut s, 0, -1).is_none());
        assert!(move_category(&mut s, 3, 1).is_none());
    }

    #[test]
    fn empty_text_deletes_instead_of_leaving_a_blank_row() {
        let mut s = fixture();
        assert!(set_text(&mut s, "t1", "   "));
        assert!(find(&s, "t1").is_none());
        let st = add_subtask(&mut s, "t0").unwrap();
        assert!(set_subtask_text(&mut s, "t0", &st, ""));
        assert!(find(&s, "t0").unwrap().subtasks.is_empty());
    }

    #[test]
    fn clear_completed_only_touches_the_active_category() {
        let mut s = fixture();
        toggle_todo(&mut s, "t0");
        toggle_todo(&mut s, "t3");
        assert_eq!(clear_completed(&mut s), 1);
        assert_eq!(s.categories[0].todo_items.len(), 2);
        assert_eq!(s.categories[1].todo_items.len(), 1);
    }

    #[test]
    fn timeline_new_item_goes_to_the_chosen_todo_category() {
        let mut s = fixture();
        let id = add_timeline_item(&mut s, "c-life", "开会", parse_flexible("2026-08-25T09:00"))
            .expect("待办分类应接受时间轴新建");
        assert_eq!(s.categories[1].todo_items[0].id, id);
        assert!(add_timeline_item(&mut s, "c-secret", "x", None).is_none());
        assert!(add_timeline_item(&mut s, "c-tl", "x", None).is_none());
        assert!(add_timeline_item(&mut s, "c-life", "  ", None).is_none());
    }

    #[test]
    fn pin_toggles_both_ways() {
        let mut s = fixture();
        assert_eq!(s.categories[0].todo_items[2].id, "t2");
        assert!(toggle_pinned(&mut s, "t2"));
        assert!(find(&s, "t2").unwrap().is_pinned);
        assert_eq!(s.categories[0].todo_items[0].id, "t2");

        assert!(toggle_pinned(&mut s, "t2"));
        assert!(!find(&s, "t2").unwrap().is_pinned);
        assert!(!toggle_pinned(&mut s, "nope"));
    }
}
