use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Weekday};
use serde::{Deserialize, Serialize};

pub fn parse_flexible(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    const DATETIME_FORMATS: &[&str] = &[
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y/%m/%d %H:%M",
    ];
    for fmt in DATETIME_FORMATS {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Some(dt);
        }
    }
    for fmt in ["%Y-%m-%d", "%Y/%m/%d"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return d.and_hms_opt(0, 0, 0);
        }
    }
    None
}

pub fn to_iso(dt: NaiveDateTime) -> String {
    dt.format("%Y-%m-%dT%H:%M").to_string()
}

pub fn parse_legacy_relative(s: &str, base: NaiveDate) -> Option<NaiveDateTime> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(dt) = parse_flexible(s) {
        return Some(dt);
    }
    let lower = s.to_ascii_lowercase();
    let (hour, minute) = extract_clock(&lower).unwrap_or((18, 0));

    let date = if lower.contains("yesterday") || lower.contains("昨") {
        base - Duration::days(1)
    } else if lower.contains("tomorrow") || lower.contains("明") {
        base + Duration::days(1)
    } else if lower.contains("today") || lower.contains("今") {
        base
    } else if lower.contains("weekend") || lower.contains("周末") {
        let saturday = start_of_week_date(base) + Duration::days(5);
        if saturday < base {
            saturday + Duration::days(7)
        } else {
            saturday
        }
    } else if lower.contains("overdue") {
        base - Duration::days(1)
    } else {
        return None;
    };
    date.and_hms_opt(hour, minute, 0)
}

fn extract_clock(s: &str) -> Option<(u32, u32)> {
    let bytes: Vec<char> = s.chars().collect();
    for i in 0..bytes.len() {
        if bytes[i] == ':' && i > 0 && i + 2 < bytes.len() + 1 {
            let mut h_start = i;
            while h_start > 0 && bytes[h_start - 1].is_ascii_digit() {
                h_start -= 1;
            }
            let mut m_end = i + 1;
            while m_end < bytes.len() && bytes[m_end].is_ascii_digit() {
                m_end += 1;
            }
            let h: String = bytes[h_start..i].iter().collect();
            let m: String = bytes[i + 1..m_end].iter().collect();
            if let (Ok(h), Ok(m)) = (h.parse::<u32>(), m.parse::<u32>()) {
                if h < 24 && m < 60 {
                    return Some((h, m));
                }
            }
        }
    }
    None
}

pub fn start_of_week_date(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub fn last_day_of_month(year: i32, month: u32) -> NaiveDate {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, month, 28).expect("每个月都有 28 日"))
}

fn end_of_day(d: NaiveDate) -> NaiveDateTime {
    d.and_hms_milli_opt(23, 59, 59, 999)
        .expect("23:59:59.999 恒有效")
}

fn start_of_day(d: NaiveDate) -> NaiveDateTime {
    d.and_hms_opt(0, 0, 0).expect("00:00:00 恒有效")
}

#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub start_of_today: NaiveDateTime,
    pub end_of_today: NaiveDateTime,
    pub start_of_week: NaiveDateTime,
    pub end_of_week: NaiveDateTime,
    pub start_of_month: NaiveDateTime,
    pub end_of_month: NaiveDateTime,
}

impl Bounds {
    pub fn new(now: NaiveDateTime) -> Self {
        let today = now.date();
        let week_start = start_of_week_date(today);
        let month_start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
        Bounds {
            start_of_today: start_of_day(today),
            end_of_today: end_of_day(today),
            start_of_week: start_of_day(week_start),
            end_of_week: end_of_day(week_start + Duration::days(6)),
            start_of_month: start_of_day(month_start),
            end_of_month: end_of_day(last_day_of_month(today.year(), today.month())),
        }
    }

    pub fn contains_today(&self, dt: NaiveDateTime) -> bool {
        dt >= self.start_of_today && dt <= self.end_of_today
    }

    pub fn contains_week(&self, dt: NaiveDateTime) -> bool {
        dt >= self.start_of_week && dt <= self.end_of_week
    }

    pub fn contains_month(&self, dt: NaiveDateTime) -> bool {
        dt >= self.start_of_month && dt <= self.end_of_month
    }
}

pub fn format_smart(due: NaiveDateTime, now: NaiveDateTime) -> String {
    let today = now.date();
    let d = due.date();
    let clock = due.format("%H:%M").to_string();

    if d == today {
        format!("今日 {clock}")
    } else if d == today + Duration::days(1) {
        format!("明日 {clock}")
    } else if d == today - Duration::days(1) {
        format!("昨日 {clock}")
    } else if d.year() == today.year() {
        format!("{}月{}日 {}", d.month(), d.day(), clock)
    } else {
        format!("{} {}", d.format("%Y-%m-%d"), clock)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bucket {
    Overdue,
    Today,
    Tomorrow,
    DayAfter,
    ThisWeek,
    ThisMonth,
    Later,
    Someday,
}

impl Bucket {
    /// 稳定的分组标识，供前端做 v-for key 与样式钩子。
    pub fn key(self) -> &'static str {
        match self {
            Bucket::Overdue => "overdue",
            Bucket::Today => "today",
            Bucket::Tomorrow => "tomorrow",
            Bucket::DayAfter => "day_after",
            Bucket::ThisWeek => "this_week",
            Bucket::ThisMonth => "this_month",
            Bucket::Later => "later",
            Bucket::Someday => "someday",
        }
    }

    pub fn order(self) -> i32 {
        match self {
            Bucket::Overdue => 0,
            Bucket::Today => 1,
            Bucket::Tomorrow => 2,
            Bucket::DayAfter => 3,
            Bucket::ThisWeek => 4,
            Bucket::ThisMonth => 5,
            Bucket::Later => 6,
            Bucket::Someday => 7,
        }
    }

    pub fn label(self, now: NaiveDateTime) -> String {
        let today = now.date();
        match self {
            Bucket::Overdue => "已逾期".to_string(),
            Bucket::Today => format!("今日待办 ({}月{}日)", today.month(), today.day()),
            Bucket::Tomorrow => "明日待办".to_string(),
            Bucket::DayAfter => "后天待办".to_string(),
            Bucket::ThisWeek => "本周后续".to_string(),
            Bucket::ThisMonth => "本月待办".to_string(),
            Bucket::Later => "远期规划".to_string(),
            Bucket::Someday => "待定安排".to_string(),
        }
    }
}

pub fn classify(due: Option<NaiveDateTime>, completed: bool, now: NaiveDateTime) -> Bucket {
    let Some(due) = due else {
        return Bucket::Someday;
    };
    if !completed && due < now {
        return Bucket::Overdue;
    }
    let today = now.date();
    let d = due.date();
    if d == today {
        Bucket::Today
    } else if d == today + Duration::days(1) {
        Bucket::Tomorrow
    } else if d == today + Duration::days(2) {
        Bucket::DayAfter
    } else {
        let b = Bounds::new(now);
        if due <= b.end_of_week {
            Bucket::ThisWeek
        } else if due <= b.end_of_month {
            Bucket::ThisMonth
        } else {
            Bucket::Later
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub label: &'static str,
    pub due: Option<NaiveDateTime>,
    pub color: &'static str,
}

fn at(d: NaiveDate, h: u32, m: u32) -> NaiveDateTime {
    d.and_hms_opt(h, m, 0).unwrap_or_else(|| start_of_day(d))
}

pub fn presets(now: NaiveDateTime) -> Vec<Preset> {
    let today = now.date();
    let week_start = start_of_week_date(today);
    let sunday = week_start + Duration::days(6);
    let next_monday = week_start + Duration::days(7);
    let month_last = last_day_of_month(today.year(), today.month());
    let next_month_first = month_last + Duration::days(1);

    vec![
        Preset {
            label: "今天",
            due: Some(at(today, 18, 0)),
            color: "#3b82f6",
        },
        Preset {
            label: "明天",
            due: Some(at(today + Duration::days(1), 18, 0)),
            color: "#3b82f6",
        },
        Preset {
            label: "后天",
            due: Some(at(today + Duration::days(2), 18, 0)),
            color: "#3b82f6",
        },
        Preset {
            label: "本周",
            due: Some(at(sunday, 18, 0)),
            color: "#8b5cf6",
        },
        Preset {
            label: "下周",
            due: Some(at(next_monday, 9, 0)),
            color: "#8b5cf6",
        },
        Preset {
            label: "本月",
            due: Some(at(month_last, 18, 0)),
            color: "#f59e0b",
        },
        Preset {
            label: "下月",
            due: Some(at(next_month_first, 9, 0)),
            color: "#f59e0b",
        },
        Preset {
            label: "待定",
            due: None,
            color: "#f43f5e",
        },
    ]
}

pub fn picker_presets(now: NaiveDateTime) -> Vec<Preset> {
    let today = now.date();
    let week_start = start_of_week_date(today);
    vec![
        Preset {
            label: "今日 18:00",
            due: Some(at(today, 18, 0)),
            color: "#3b82f6",
        },
        Preset {
            label: "明日 09:00",
            due: Some(at(today + Duration::days(1), 9, 0)),
            color: "#3b82f6",
        },
        Preset {
            label: "明日 18:00",
            due: Some(at(today + Duration::days(1), 18, 0)),
            color: "#3b82f6",
        },
        Preset {
            label: "本周五 18:00",
            due: Some(at(week_start + Duration::days(4), 18, 0)),
            color: "#8b5cf6",
        },
        Preset {
            label: "下周一 09:00",
            due: Some(at(week_start + Duration::days(7), 9, 0)),
            color: "#8b5cf6",
        },
        Preset {
            label: "本周六 10:00",
            due: Some(at(week_start + Duration::days(5), 10, 0)),
            color: "#10b981",
        },
    ]
}

pub const CLOCK_CHOICES: &[&str] = &["09:00", "12:00", "14:30", "18:00", "20:00", "22:00"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DayCell {
    pub date: NaiveDate,
    pub day: u32,
    pub in_month: bool,
    pub is_today: bool,
    pub is_weekend: bool,
}

pub fn month_grid(year: i32, month: u32, now: NaiveDateTime) -> Vec<DayCell> {
    let today = now.date();
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
    let grid_start = start_of_week_date(first);
    (0..42)
        .map(|i| {
            let d = grid_start + Duration::days(i);
            DayCell {
                date: d,
                day: d.day(),
                in_month: d.month() == month && d.year() == year,
                is_today: d == today,
                is_weekend: matches!(d.weekday(), Weekday::Sat | Weekday::Sun),
            }
        })
        .collect()
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    All,
    Day,
    Week,
    Month,
    Someday,
}

impl Period {
    pub fn from_key(key: &str) -> Period {
        match key {
            "day" => Period::Day,
            "week" => Period::Week,
            "month" => Period::Month,
            "someday" => Period::Someday,
            _ => Period::All,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Period::All => "all",
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
            Period::Someday => "someday",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Period::All => "全部",
            Period::Day => "今天",
            Period::Week => "本周",
            Period::Month => "本月",
            Period::Someday => "待定",
        }
    }

    pub const ALL: [Period; 5] = [
        Period::All,
        Period::Day,
        Period::Week,
        Period::Month,
        Period::Someday,
    ];

    pub fn matches(self, due: Option<NaiveDateTime>, bounds: &Bounds) -> bool {
        match (self, due) {
            (Period::All, _) => true,
            (Period::Someday, None) => true,
            (Period::Someday, Some(_)) => false,
            (_, None) => false,
            (Period::Day, Some(d)) => bounds.contains_today(d) || d < bounds.start_of_today,
            (Period::Week, Some(d)) => bounds.contains_week(d) || d < bounds.start_of_week,
            (Period::Month, Some(d)) => bounds.contains_month(d) || d < bounds.start_of_month,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(s: &str) -> NaiveDateTime {
        parse_flexible(s).expect("测试用时间字符串必须可解析")
    }

    #[test]
    fn parse_flexible_accepts_prototype_and_legacy_forms() {
        assert_eq!(dt("2026-08-21T18:00"), dt("2026-08-21 18:00:00"));
        assert_eq!(dt("2026-08-21T18:00:00"), dt("2026-08-21 18:00"));
        assert_eq!(dt("2026-08-21").format("%H:%M").to_string(), "00:00");
        assert!(parse_flexible("").is_none());
        assert!(parse_flexible("today 18:00").is_none());
    }

    #[test]
    fn legacy_relative_words_resolve_against_base_date() {
        let base = NaiveDate::from_ymd_opt(2026, 8, 21).unwrap();
        assert_eq!(
            parse_legacy_relative("today 18:00", base),
            Some(dt("2026-08-21T18:00"))
        );
        assert_eq!(
            parse_legacy_relative("tomorrow 10:00", base),
            Some(dt("2026-08-22T10:00"))
        );
        assert_eq!(
            parse_legacy_relative("yesterday 12:30", base),
            Some(dt("2026-08-20T12:30"))
        );
        assert_eq!(
            parse_legacy_relative("weekend 09:00", base),
            Some(dt("2026-08-22T09:00"))
        );
        assert_eq!(
            parse_legacy_relative("today", base),
            Some(dt("2026-08-21T18:00"))
        );
        assert_eq!(parse_legacy_relative("", base), None);
        assert_eq!(parse_legacy_relative("下周开会", base), None);
    }

    #[test]
    fn iso_roundtrip_is_prototype_compatible() {
        let v = dt("2026-12-31T23:59");
        assert_eq!(to_iso(v), "2026-12-31T23:59");
        assert_eq!(parse_flexible(&to_iso(v)), Some(v));
    }

    #[test]
    fn week_starts_on_monday_everywhere() {
        let sunday = NaiveDate::from_ymd_opt(2026, 8, 23).unwrap();
        assert_eq!(
            start_of_week_date(sunday),
            NaiveDate::from_ymd_opt(2026, 8, 17).unwrap()
        );
        let monday = NaiveDate::from_ymd_opt(2026, 8, 17).unwrap();
        assert_eq!(start_of_week_date(monday), monday);

        let b = Bounds::new(dt("2026-08-23T12:00"));
        assert_eq!(
            b.start_of_week.date(),
            NaiveDate::from_ymd_opt(2026, 8, 17).unwrap()
        );
        assert_eq!(b.end_of_week.date(), sunday);
    }

    #[test]
    fn last_day_of_month_handles_leap_years() {
        assert_eq!(last_day_of_month(2024, 2).day(), 29);
        assert_eq!(last_day_of_month(2026, 2).day(), 28);
        assert_eq!(
            last_day_of_month(2026, 12),
            NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
        );
    }

    #[test]
    fn format_smart_matches_prototype_rules() {
        let now = dt("2026-08-21T09:00");
        assert_eq!(format_smart(dt("2026-08-21T18:00"), now), "今日 18:00");
        assert_eq!(format_smart(dt("2026-08-22T09:30"), now), "明日 09:30");
        assert_eq!(format_smart(dt("2026-08-20T12:30"), now), "昨日 12:30");
        assert_eq!(format_smart(dt("2026-11-03T08:05"), now), "11月3日 08:05");
        assert_eq!(
            format_smart(dt("2027-01-02T08:05"), now),
            "2027-01-02 08:05"
        );
    }

    #[test]
    fn overdue_only_applies_to_unfinished_items() {
        let now = dt("2026-08-21T12:00");
        let past = Some(dt("2026-08-21T09:00"));
        assert_eq!(classify(past, false, now), Bucket::Overdue);
        assert_eq!(classify(past, true, now), Bucket::Today);
        assert_eq!(classify(None, false, now), Bucket::Someday);
    }

    #[test]
    fn classify_walks_the_eight_buckets() {
        let now = dt("2026-08-21T12:00");
        assert_eq!(
            classify(Some(dt("2026-08-21T18:00")), false, now),
            Bucket::Today
        );
        assert_eq!(
            classify(Some(dt("2026-08-22T18:00")), false, now),
            Bucket::Tomorrow
        );
        assert_eq!(
            classify(Some(dt("2026-08-23T18:00")), false, now),
            Bucket::DayAfter
        );
        assert_eq!(
            classify(Some(dt("2026-08-28T18:00")), false, now),
            Bucket::ThisMonth
        );
        assert_eq!(
            classify(Some(dt("2026-09-10T18:00")), false, now),
            Bucket::Later
        );

        let mon = dt("2026-08-17T09:00");
        assert_eq!(
            classify(Some(dt("2026-08-21T18:00")), false, mon),
            Bucket::ThisWeek
        );
    }

    #[test]
    fn bucket_order_is_display_order() {
        let mut all = [
            Bucket::Someday,
            Bucket::Later,
            Bucket::Today,
            Bucket::Overdue,
            Bucket::ThisMonth,
            Bucket::Tomorrow,
            Bucket::ThisWeek,
            Bucket::DayAfter,
        ];
        all.sort_by_key(|b| b.order());
        assert_eq!(all[0], Bucket::Overdue);
        assert_eq!(all[7], Bucket::Someday);
    }

    #[test]
    fn presets_use_real_boundaries_not_fudged_offsets() {
        let now = dt("2026-08-21T12:00");
        let p = presets(now);
        let by = |name: &str| p.iter().find(|x| x.label == name).unwrap().due;
        assert_eq!(by("今天"), Some(dt("2026-08-21T18:00")));
        assert_eq!(by("后天"), Some(dt("2026-08-23T18:00")));
        assert_eq!(by("本周"), Some(dt("2026-08-23T18:00")));
        assert_eq!(by("下周"), Some(dt("2026-08-24T09:00")));
        assert_eq!(by("本月"), Some(dt("2026-08-31T18:00")));
        assert_eq!(by("下月"), Some(dt("2026-09-01T09:00")));
        assert_eq!(by("待定"), None);
    }

    #[test]
    fn presets_cross_year_end() {
        let now = dt("2026-12-30T12:00");
        let p = presets(now);
        let by = |name: &str| p.iter().find(|x| x.label == name).unwrap().due;
        assert_eq!(by("本月"), Some(dt("2026-12-31T18:00")));
        assert_eq!(by("下月"), Some(dt("2027-01-01T09:00")));
        assert_eq!(by("下周"), Some(dt("2027-01-04T09:00")));
    }

    #[test]
    fn picker_presets_are_within_the_current_week() {
        let now = dt("2026-08-21T12:00");
        let p = picker_presets(now);
        let by = |name: &str| p.iter().find(|x| x.label == name).unwrap().due;
        assert_eq!(by("本周五 18:00"), Some(dt("2026-08-21T18:00")));
        assert_eq!(by("本周六 10:00"), Some(dt("2026-08-22T10:00")));
        assert_eq!(by("下周一 09:00"), Some(dt("2026-08-24T09:00")));
    }

    #[test]
    fn month_grid_is_monday_aligned_and_42_cells() {
        let now = dt("2026-08-21T12:00");
        let g = month_grid(2026, 8, now);
        assert_eq!(g.len(), 42);
        assert_eq!(g[0].date, NaiveDate::from_ymd_opt(2026, 7, 27).unwrap());
        assert!(!g[0].in_month);
        assert_eq!(g.iter().filter(|c| c.in_month).count(), 31);
        assert_eq!(g.iter().filter(|c| c.is_today).count(), 1);
        assert!(g.iter().filter(|c| c.is_weekend).count() >= 12);
    }

    #[test]
    fn shift_month_wraps_years() {
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 8, 5), (2027, 1));
    }

    #[test]
    fn period_filter_keeps_overdue_visible() {
        let now = dt("2026-08-21T12:00");
        let b = Bounds::new(now);
        let overdue = Some(dt("2026-08-19T09:00"));
        assert!(Period::Day.matches(overdue, &b));
        assert!(Period::Week.matches(overdue, &b));
        assert!(Period::Month.matches(overdue, &b));
        assert!(!Period::Someday.matches(overdue, &b));
        assert!(Period::Someday.matches(None, &b));
        assert!(!Period::Day.matches(None, &b));
        assert!(Period::All.matches(None, &b));
        assert!(!Period::Month.matches(Some(dt("2026-09-05T09:00")), &b));
    }

    #[test]
    fn period_keys_roundtrip() {
        for p in Period::ALL {
            assert_eq!(Period::from_key(p.key()), p);
        }
        assert_eq!(Period::from_key("bogus"), Period::All);
    }
}
