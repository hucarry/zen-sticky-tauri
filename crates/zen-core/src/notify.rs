use crate::models::{AppState, CategoryType};
use chrono::{Duration, NaiveDateTime};
use std::collections::HashSet;

/// 收集刚到期（过去 5 分钟内）且尚未提醒的未完成待办。
/// 同一个 `(id, due_at)` 在进程内只提醒一次；若用户修改了截止时间会重新触发。
pub fn collect_due_notifications(
    state: &AppState,
    now: NaiveDateTime,
    notified: &mut HashSet<(String, NaiveDateTime)>,
) -> Vec<(String, String)> {
    let window_start = now - Duration::minutes(5);
    let mut due_list = Vec::new();
    for cat in &state.categories {
        if cat.cat_type != CategoryType::Todo {
            continue;
        }
        for item in &cat.todo_items {
            if item.completed {
                continue;
            }
            let Some(due_at) = item.due_at else {
                continue;
            };
            if due_at <= now && due_at >= window_start {
                let key = (item.id.clone(), due_at);
                if notified.insert(key) {
                    due_list.push((cat.name.clone(), item.text.clone()));
                }
            }
        }
    }
    due_list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Category, TodoItem};

    #[test]
    fn collect_due_notifications_fires_once_per_due_time() {
        let now = crate::datetime::parse_flexible("2026-08-21T18:00").unwrap();
        let mut cat = Category::new(CategoryType::Todo, "工作", 0);
        cat.todo_items
            .push(TodoItem::new("刚到期", Some(now - Duration::minutes(1))));
        cat.todo_items
            .push(TodoItem::new("还没到", Some(now + Duration::minutes(10))));
        cat.todo_items
            .push(TodoItem::new("太久前逾期", Some(now - Duration::hours(2))));
        let mut done = TodoItem::new("已完成", Some(now - Duration::minutes(1)));
        done.completed = true;
        cat.todo_items.push(done);

        let mut state = AppState::default();
        state.categories.push(cat);
        let mut notified = HashSet::new();

        let first = collect_due_notifications(&state, now, &mut notified);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0], ("工作".to_string(), "刚到期".to_string()));

        let second = collect_due_notifications(&state, now, &mut notified);
        assert!(second.is_empty());
    }
}
