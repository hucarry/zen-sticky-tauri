use crate::actions;
use crate::datetime;
use crate::models::AppState;
use chrono::NaiveDateTime;
use serde::Serialize;

/// 时间轴的一行。文案与分桶全部由核心层算好，UI 只负责渲染。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TimelineGroup {
    pub id: String,
    pub title: String,
    pub rows: Vec<TimelineRow>,
}

/// 把 (桶, 行) 序列按首次出现顺序归组。
pub fn assemble_groups(
    items: Vec<(datetime::Bucket, TimelineRow)>,
    now: NaiveDateTime,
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

/// 根据当前激活的（或指定）时间轴分类筛选，组装时间轴分组。
pub fn build_timeline_groups(state: &AppState, now: NaiveDateTime) -> Vec<TimelineGroup> {
    let (scope, period) = match state.categories.get(state.active_index) {
        Some(cat) => (
            cat.timeline_scope.clone(),
            datetime::Period::from_key(&cat.timeline_period),
        ),
        None => ("all".to_string(), datetime::Period::All),
    };

    let items = actions::timeline_entries(state, now, &scope, period)
        .into_iter()
        .map(|entry| {
            let cat = &state.categories[entry.cat];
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(y: i32, m: u32, d: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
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
}
