//! 读取历史与外部数据格式，统一升级到 schema v3。

use crate::datetime::{parse_legacy_relative, to_iso};
use crate::models::{AppState, CategoryType, DEFAULT_THEME_INDEX, PALETTES, SCHEMA_VERSION};
use chrono::NaiveDate;
use serde_json::{json, Map, Value};

pub const BACKUP_FORMAT: &str = "zen_sticky_backup";

#[derive(Debug)]
pub enum MigrateError {
    NotJson(String),
    Unrecognized,
    Invalid(String),
    TooNew(u32),
}

impl std::fmt::Display for MigrateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MigrateError::NotJson(e) => write!(f, "文件不是合法的 JSON：{e}"),
            MigrateError::Unrecognized => {
                write!(
                    f,
                    "这不像 Zen Sticky 的数据文件（既不是备份信封，也不是分类列表）"
                )
            }
            MigrateError::Invalid(e) => write!(f, "数据结构无法识别：{e}"),
            MigrateError::TooNew(v) => {
                write!(
                    f,
                    "备份来自更新的版本（v{v}），当前程序最高支持 v{SCHEMA_VERSION}"
                )
            }
        }
    }
}

impl std::error::Error for MigrateError {}

pub fn load_any(raw: &str, today: NaiveDate) -> Result<AppState, MigrateError> {
    let value: Value =
        serde_json::from_str(raw).map_err(|e| MigrateError::NotJson(e.to_string()))?;
    from_value(value, today)
}

pub fn from_value(value: Value, today: NaiveDate) -> Result<AppState, MigrateError> {
    let state_value = match value {
        Value::Array(cats) => json!({ "categories": Value::Array(cats) }),
        Value::Object(obj) => unwrap_envelope(obj)?,
        _ => return Err(MigrateError::Unrecognized),
    };
    normalize_state(state_value, today)
}

fn unwrap_envelope(obj: Map<String, Value>) -> Result<Value, MigrateError> {
    let is_envelope = obj.get("format").and_then(Value::as_str) == Some(BACKUP_FORMAT);
    if is_envelope {
        if let Some(v) = obj.get("version").and_then(Value::as_u64) {
            if v as u32 > SCHEMA_VERSION {
                return Err(MigrateError::TooNew(v as u32));
            }
        }
        return obj
            .get("state")
            .cloned()
            .ok_or(MigrateError::Invalid("备份信封里缺少 state".to_string()));
    }
    if obj.contains_key("categories") {
        return Ok(Value::Object(obj));
    }
    Err(MigrateError::Unrecognized)
}

fn normalize_state(value: Value, today: NaiveDate) -> Result<AppState, MigrateError> {
    let obj = value
        .as_object()
        .cloned()
        .ok_or(MigrateError::Unrecognized)?;
    let cats_in = obj
        .get("categories")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut cats_out = Vec::with_capacity(cats_in.len());
    let mut seen_unique: Vec<CategoryType> = Vec::new();
    for cat in cats_in {
        // 唯一性判定必须发生在归一化之前。normalize_category 会在 secret 分支把正文
        // 搬进密文信封并清空 memo_text，如果归一化之后再降级并把 secret 置空，
        // 正文和密文会同时消失。先改类型，再归一化，重复的私密分类就会走 normal
        // 分支，正文原样保留。
        let mut cat = cat;
        let raw_type = cat
            .as_object()
            .and_then(|src| read_str(src, &["cat_type", "catType", "type"]))
            .map(|s| CategoryType::from_key(&s))
            .unwrap_or(CategoryType::Todo);
        if raw_type.is_unique() {
            if seen_unique.contains(&raw_type) {
                if let Some(obj) = cat.as_object_mut() {
                    let demoted = json!(CategoryType::Normal.key());
                    obj.insert("cat_type".into(), demoted.clone());
                    obj.insert("catType".into(), demoted.clone());
                    obj.insert("type".into(), demoted);
                }
            } else {
                seen_unique.push(raw_type);
            }
        }
        if let Some(normalized) = normalize_category(&cat, today) {
            cats_out.push(Value::Object(normalized));
        }
    }

    let mut out = Map::new();
    out.insert("schema_version".into(), json!(SCHEMA_VERSION));
    out.insert("categories".into(), Value::Array(cats_out));
    out.insert(
        "active_index".into(),
        json!(read_usize(&obj, &["active_index", "activeIndex"])),
    );
    out.insert(
        "is_pinned".into(),
        json!(read_bool(&obj, &["is_pinned", "isPinned", "alwaysOnTop"])),
    );
    if let Some(g) = obj
        .get("window_geometry")
        .or_else(|| obj.get("windowGeometry"))
    {
        out.insert("window_geometry".into(), g.clone());
    }

    let mut state: AppState = serde_json::from_value(Value::Object(out))
        .map_err(|e| MigrateError::Invalid(e.to_string()))?;
    dedupe_ids(&mut state);
    state.clamp_active();
    Ok(state)
}

fn dedupe_ids(state: &mut AppState) {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for cat in &mut state.categories {
        if cat.id.is_empty() || !seen.insert(cat.id.clone()) {
            cat.id = crate::models::new_id("cat");
            seen.insert(cat.id.clone());
        }
        for item in &mut cat.todo_items {
            if item.id.is_empty() || !seen.insert(item.id.clone()) {
                item.id = crate::models::new_id("td");
                seen.insert(item.id.clone());
            }
            for sub in &mut item.subtasks {
                if sub.id.is_empty() || !seen.insert(sub.id.clone()) {
                    sub.id = crate::models::new_id("st");
                    seen.insert(sub.id.clone());
                }
            }
        }
    }
}

fn normalize_category(cat: &Value, today: NaiveDate) -> Option<Map<String, Value>> {
    let src = cat.as_object()?;
    let cat_type = read_str(src, &["cat_type", "catType", "type"])
        .map(|s| CategoryType::from_key(&s))
        .unwrap_or(CategoryType::Todo);

    let mut out = Map::new();
    out.insert(
        "id".into(),
        json!(read_str(src, &["id"]).unwrap_or_else(|| crate::models::new_id("cat"))),
    );
    out.insert("cat_type".into(), json!(cat_type.key()));
    out.insert(
        "name".into(),
        json!(strip_leading_icon(
            &read_str(src, &["name"]).unwrap_or_else(|| cat_type.default_name().to_string())
        )),
    );
    out.insert("theme_index".into(), json!(resolve_theme_index(src)));
    out.insert(
        "is_hidden".into(),
        json!(read_bool(src, &["is_hidden", "isHidden"])),
    );
    out.insert(
        "is_completed_collapsed".into(),
        json!(read_bool(
            src,
            &["is_completed_collapsed", "isCompletedCollapsed"]
        )),
    );
    out.insert(
        "timeline_scope".into(),
        json!(read_str(src, &["timeline_scope", "timelineCategoryScope"])
            .unwrap_or_else(|| "all".to_string())),
    );
    out.insert(
        "timeline_period".into(),
        json!(normalize_period(read_str(
            src,
            &["timeline_period", "timelinePeriodScope"]
        ))),
    );
    out.insert(
        "memo_image_path".into(),
        json!(read_str(src, &["memo_image_path", "memoImagePath"]).unwrap_or_default()),
    );

    let items = src
        .get("todo_items")
        .or_else(|| src.get("todoItems"))
        .or_else(|| src.get("timelineItems"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|i| normalize_item(i, today))
                .map(Value::Object)
                .collect::<Vec<Value>>()
        })
        .unwrap_or_default();
    out.insert("todo_items".into(), Value::Array(items));

    let memo = read_str(src, &["memo_text", "memoText"])
        .or_else(|| read_str(src, &["memoHtml", "memo_html"]).map(|h| html_to_markdown(&h)))
        .unwrap_or_default();

    if cat_type == CategoryType::Secret {
        if let Some(sealed) = src.get("secret").filter(|v| v.is_object()) {
            out.insert("secret".into(), sealed.clone());
            out.insert("memo_text".into(), json!(""));
        } else if let Some(pin) = read_str(src, &["password", "pin"]) {
            match crate::crypto::seal(&pin, &memo) {
                Ok(sealed) => {
                    out.insert("secret".into(), serde_json::to_value(sealed).ok()?);
                    out.insert("memo_text".into(), json!(""));
                }
                Err(_) => {
                    out.insert("secret".into(), Value::Null);
                    out.insert("memo_text".into(), json!(memo));
                }
            }
        } else {
            // 老数据里既没有密文信封也没有密码字段 —— 说明它本来就是明文存的。
            // 绝不替用户编一个默认 PIN：那既给不了真正的保护（常量人人可知），
            // 又可能让用户因为不知道 PIN 而永久取不回自己的内容。
            // 保留明文并让 secret 为空，由界面提示用户首次设置 PIN。
            out.insert("secret".into(), Value::Null);
            out.insert("memo_text".into(), json!(memo));
        }
    } else {
        out.insert("secret".into(), Value::Null);
        out.insert("memo_text".into(), json!(memo));
    }

    Some(out)
}

fn normalize_item(item: &Value, today: NaiveDate) -> Option<Map<String, Value>> {
    let src = item.as_object()?;
    let mut out = Map::new();
    out.insert(
        "id".into(),
        json!(read_str(src, &["id"]).unwrap_or_else(|| crate::models::new_id("td"))),
    );
    out.insert(
        "text".into(),
        json!(read_str(src, &["text", "content"]).unwrap_or_default()),
    );

    let raw_due = read_str(
        src,
        &["due_at", "dueAt", "dueDatetime", "due_datetime", "datetime"],
    );
    let due = raw_due
        .as_deref()
        .and_then(|s| parse_legacy_relative(s, today));
    out.insert(
        "due_at".into(),
        due.map(|d| json!(to_iso(d))).unwrap_or(Value::Null),
    );

    out.insert("completed".into(), json!(read_bool(src, &["completed"])));
    out.insert(
        "is_pinned".into(),
        json!(read_bool(src, &["is_pinned", "isPinned"])),
    );
    out.insert(
        "subtasks_collapsed".into(),
        json!(read_bool(
            src,
            &["subtasks_collapsed", "isSubtasksCollapsed"]
        )),
    );

    let subtasks = src
        .get("subtasks")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    let so = s.as_object()?;
                    Some(json!({
                        "id": read_str(so, &["id"]).unwrap_or_else(|| crate::models::new_id("st")),
                        "text": read_str(so, &["text", "content"]).unwrap_or_default(),
                        "completed": read_bool(so, &["completed"]),
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    out.insert("subtasks".into(), Value::Array(subtasks));
    Some(out)
}

fn resolve_theme_index(src: &Map<String, Value>) -> usize {
    if let Some(i) = src
        .get("theme_index")
        .or_else(|| src.get("themeIndex"))
        .and_then(Value::as_u64)
    {
        return (i as usize) % PALETTES.len();
    }
    if let Some(id) = src
        .get("theme")
        .and_then(|t| t.get("id"))
        .and_then(Value::as_str)
    {
        if let Some(pos) = PALETTES.iter().position(|p| p.id == id) {
            return pos;
        }
    }
    if let Some(color) = read_str(src, &["tab_color", "tabColor"]) {
        let color = color.to_ascii_lowercase();
        if let Some(pos) = PALETTES.iter().position(|p| p.tab_color == color) {
            return pos;
        }
    }
    DEFAULT_THEME_INDEX
}

fn normalize_period(raw: Option<String>) -> String {
    crate::datetime::Period::from_key(raw.as_deref().unwrap_or("all"))
        .key()
        .to_string()
}

fn strip_leading_icon(name: &str) -> String {
    let trimmed = name.trim();
    for t in CategoryType::ALL {
        if let Some(rest) = trimmed.strip_prefix(t.icon()) {
            let rest = rest.trim();
            return if rest.is_empty() {
                t.default_name().to_string()
            } else {
                rest.to_string()
            };
        }
    }
    if trimmed.is_empty() {
        "未命名".to_string()
    } else {
        trimmed.to_string()
    }
}

fn read_str(src: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|k| src.get(*k))
        .find_map(Value::as_str)
        .map(|s| s.to_string())
}

fn read_bool(src: &Map<String, Value>, keys: &[&str]) -> bool {
    keys.iter()
        .filter_map(|k| src.get(*k))
        .find_map(Value::as_bool)
        .unwrap_or(false)
}

fn read_usize(src: &Map<String, Value>, keys: &[&str]) -> usize {
    keys.iter()
        .filter_map(|k| src.get(*k))
        .find_map(Value::as_u64)
        .unwrap_or(0) as usize
}

pub fn html_to_markdown(html: &str) -> String {
    let mut out = String::new();
    let mut lists: Vec<Option<usize>> = Vec::new();
    let bytes: Vec<char> = html.chars().collect();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == '<' {
            let Some(end) = (i + 1..bytes.len()).find(|&j| bytes[j] == '>') else {
                out.push('<');
                i += 1;
                continue;
            };
            let raw: String = bytes[i + 1..end].iter().collect();
            i = end + 1;
            let closing = raw.starts_with('/');
            let name: String = raw
                .trim_start_matches('/')
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();

            match (name.as_str(), closing) {
                ("h1", false) => out.push_str("\n\n# "),
                ("h2", false) => out.push_str("\n\n## "),
                ("h3", false) | ("h4", false) | ("h5", false) | ("h6", false) => {
                    out.push_str("\n\n### ")
                }
                ("h1", true)
                | ("h2", true)
                | ("h3", true)
                | ("h4", true)
                | ("h5", true)
                | ("h6", true) => out.push_str("\n\n"),
                ("br", _) => out.push('\n'),
                ("hr", _) => out.push_str("\n\n---\n\n"),
                ("p", true) | ("div", true) | ("blockquote", true) => out.push_str("\n\n"),
                ("blockquote", false) => out.push_str("\n\n> "),
                ("ul", false) => lists.push(None),
                ("ol", false) => lists.push(Some(1)),
                ("ul", true) | ("ol", true) => {
                    lists.pop();
                    out.push('\n');
                }
                ("li", false) => {
                    let depth = lists.len().saturating_sub(1);
                    out.push('\n');
                    out.push_str(&"  ".repeat(depth));
                    match lists.last_mut() {
                        Some(Some(n)) => {
                            out.push_str(&format!("{n}. "));
                            *n += 1;
                        }
                        _ => out.push_str("- "),
                    }
                }
                ("b", _) | ("strong", _) => out.push_str("**"),
                ("i", _) | ("em", _) => out.push('*'),
                ("s", _) | ("del", _) | ("strike", _) => out.push_str("~~"),
                ("code", _) => out.push('`'),
                ("u", false) => out.push_str("<u>"),
                ("u", true) => out.push_str("</u>"),
                _ => {}
            }
        } else {
            let (ch, skip) = decode_entity(&bytes, i);
            out.push_str(&ch);
            i += skip;
        }
    }
    collapse_blank_lines(&out)
}

fn decode_entity(chars: &[char], i: usize) -> (String, usize) {
    if chars[i] != '&' {
        return (chars[i].to_string(), 1);
    }
    let Some(semi) = (i + 1..(i + 12).min(chars.len())).find(|&j| chars[j] == ';') else {
        return ("&".to_string(), 1);
    };
    let name: String = chars[i + 1..semi].iter().collect();
    let decoded = match name.as_str() {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" | "#39" => "'",
        "nbsp" | "#160" => " ",
        _ => return ("&".to_string(), 1),
    };
    (decoded.to_string(), semi - i + 1)
}

fn collapse_blank_lines(s: &str) -> String {
    let mut lines: Vec<String> = s.lines().map(|l| l.trim_end().to_string()).collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut blank_run = 0;
    for line in lines.drain(..) {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        out.push(line);
    }
    out.join("\n").trim().to_string()
}

/// 导出一份备份。
///
/// `include_secrets` 决定私密便签的密文信封走不走。关掉时整个 `secret` 字段都不出现在
/// JSON 里 —— 是在这里剥掉而不是让前端过滤，否则密文已经先过了一趟 IPC 进了 webview。
/// `includes_secrets` 写进信封本身，好让人打开文件就知道这份备份含不含私密内容。
pub fn make_backup(
    state: &AppState,
    exported_at: &str,
    include_secrets: bool,
) -> Result<String, serde_json::Error> {
    let payload = if include_secrets {
        state.sanitized_for_disk()
    } else {
        state.without_secrets()
    };
    let envelope = json!({
        "format": BACKUP_FORMAT,
        "version": SCHEMA_VERSION,
        "exported_at": exported_at,
        "includes_secrets": include_secrets,
        "state": serde_json::to_value(payload)?,
    });
    serde_json::to_string_pretty(&envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datetime::parse_flexible;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 8, 21).unwrap()
    }

    #[test]
    fn reads_the_prototype_category_array() {
        let raw = r##"[
          {
            "id": "zen-cat-1", "type": "todo", "name": "工作待办",
            "tabColor": "#a78bfa", "theme": { "id": "lavender" },
            "isCompletedCollapsed": true,
            "todoItems": [
              { "id": "td1", "text": "向**部门主管**汇报", "dueDatetime": "2026-08-21T18:00",
                "completed": false, "isPinned": true, "isSubtasksCollapsed": true,
                "subtasks": [ { "id": "st1", "text": "汇总数据", "completed": true } ] },
              { "id": "td6", "text": "待定排期", "dueDatetime": "", "completed": false }
            ]
          },
          {
            "id": "zen-cat-3", "type": "timeline", "name": "日程时间轴",
            "theme": { "id": "ice_blue" },
            "timelineCategoryScope": "all", "timelinePeriodScope": "day", "todoItems": []
          }
        ]"##;
        let state = load_any(raw, today()).unwrap();
        assert_eq!(state.schema_version, SCHEMA_VERSION);
        assert_eq!(state.categories.len(), 2);

        let c0 = &state.categories[0];
        assert_eq!(c0.cat_type, CategoryType::Todo);
        assert_eq!(c0.name, "工作待办");
        assert_eq!(c0.theme_index, 4);
        assert!(c0.is_completed_collapsed);
        assert_eq!(c0.todo_items.len(), 2);

        let td1 = &c0.todo_items[0];
        assert_eq!(td1.due_at, parse_flexible("2026-08-21T18:00"));
        assert!(td1.is_pinned);
        assert!(td1.subtasks_collapsed);
        assert_eq!(td1.subtasks.len(), 1);
        assert!(td1.subtasks[0].completed);
        assert_eq!(td1.text, "向**部门主管**汇报");

        assert_eq!(c0.todo_items[1].due_at, None);

        let c1 = &state.categories[1];
        assert_eq!(c1.cat_type, CategoryType::Timeline);
        assert_eq!(c1.theme_index, 2);
        assert_eq!(c1.timeline_period, "day");
        assert_eq!(c1.timeline_scope, "all");
    }

    #[test]
    fn converts_legacy_relative_words_to_absolute_time() {
        let raw = r##"{
          "categories": [ { "id": "cat-1", "cat_type": "todo", "name": "工作待办",
            "tab_color": "#a78bfa", "theme_index": 4, "todo_items": [
              { "id": "td1", "text": "a", "due_datetime": "today 18:00", "completed": false },
              { "id": "td2", "text": "b", "due_datetime": "tomorrow 10:00", "completed": false },
              { "id": "td3", "text": "c", "due_datetime": "yesterday 12:30", "completed": true },
              { "id": "td4", "text": "d", "due_datetime": "weekend 09:00", "completed": false },
              { "id": "td5", "text": "e", "due_datetime": "", "completed": false }
            ] } ],
          "active_index": 0, "is_pinned": true }"##;
        let state = load_any(raw, today()).unwrap();
        let items = &state.categories[0].todo_items;
        assert_eq!(items[0].due_at, parse_flexible("2026-08-21T18:00"));
        assert_eq!(items[1].due_at, parse_flexible("2026-08-22T10:00"));
        assert_eq!(items[2].due_at, parse_flexible("2026-08-20T12:30"));
        assert_eq!(items[3].due_at, parse_flexible("2026-08-22T09:00"));
        assert_eq!(items[4].due_at, None);
        assert!(state.is_pinned);
    }

    #[test]
    fn legacy_plaintext_pin_is_encrypted_in_place() {
        let raw = r#"[{ "id": "c5", "type": "secret", "name": "私密备忘",
          "password": "1234", "memoHtml": "<h2>标题</h2><p>银行卡尾号 8842</p>" }]"#;
        let state = load_any(raw, today()).unwrap();
        let cat = &state.categories[0];
        assert_eq!(cat.cat_type, CategoryType::Secret);
        assert!(cat.has_pin());
        assert_eq!(cat.memo_text, "");

        let json = serde_json::to_string(&state.sanitized_for_disk()).unwrap();
        assert!(!json.contains("8842"));
        assert!(!json.contains("\"1234\""));

        let opened = crate::crypto::open("1234", cat.secret.as_ref().unwrap()).unwrap();
        assert!(opened.contains("8842"));
        assert!(opened.starts_with("## 标题"));
    }

    #[test]
    fn duplicate_unique_types_are_demoted_not_dropped() {
        let raw = r#"[
          { "id": "a", "type": "timeline", "name": "轴一" },
          { "id": "b", "type": "timeline", "name": "轴二" },
          { "id": "c", "type": "secret", "name": "密一", "password": "1234" },
          { "id": "d", "type": "secret", "name": "密二", "password": "1234" }
        ]"#;
        let state = load_any(raw, today()).unwrap();
        assert_eq!(state.categories.len(), 4);
        assert_eq!(state.categories[0].cat_type, CategoryType::Timeline);
        assert_eq!(state.categories[1].cat_type, CategoryType::Normal);
        assert_eq!(state.categories[2].cat_type, CategoryType::Secret);
        assert_eq!(state.categories[3].cat_type, CategoryType::Normal);
        assert!(!state.categories[3].has_pin());
    }

    #[test]
    fn demoting_a_duplicate_secret_keeps_its_content() {
        // 回归测试：曾经的实现先归一化（把正文搬进密文信封、清空 memo_text）
        // 再降级并把 secret 置空，导致正文与密文同时消失。
        let raw = r#"[
          { "id": "c", "type": "secret", "name": "密一", "password": "123456", "memoText": "第一份" },
          { "id": "d", "type": "secret", "name": "密二", "password": "123456", "memoText": "第二份要保住" }
        ]"#;
        let state = load_any(raw, today()).unwrap();
        assert_eq!(state.categories.len(), 2);

        assert_eq!(state.categories[0].cat_type, CategoryType::Secret);
        assert!(state.categories[0].has_pin());

        let demoted = &state.categories[1];
        assert_eq!(demoted.cat_type, CategoryType::Normal);
        assert!(!demoted.has_pin());
        assert_eq!(
            demoted.memo_text, "第二份要保住",
            "降级不该等于销毁：正文必须原样保留"
        );
    }

    #[test]
    fn legacy_secret_without_password_is_never_sealed_under_a_default_pin() {
        // 老数据没有 password 字段，说明它本来就是明文存的。替用户编一个默认 PIN
        // 既给不了真正的保护，又可能让用户永久取不回内容。
        let raw = r#"[
          { "id": "s", "type": "secret", "name": "密", "memoText": "从来没设过密码" }
        ]"#;
        let state = load_any(raw, today()).unwrap();
        let cat = &state.categories[0];

        assert_eq!(cat.cat_type, CategoryType::Secret);
        assert!(cat.secret.is_none(), "不应该凭空生成密文信封");
        assert!(!cat.has_pin(), "不应该替用户设定 PIN");
        assert_eq!(
            cat.memo_text, "从来没设过密码",
            "正文必须保留，否则用户再也拿不回来"
        );
    }

    #[test]
    fn icon_prefixed_names_from_the_old_new_tab_menu_are_cleaned() {
        let raw = r#"[
          { "id": "a", "type": "timeline", "name": "◷ 时间线" },
          { "id": "b", "type": "todo", "name": "☑ 待办" },
          { "id": "c", "type": "normal", "name": "✎" }
        ]"#;
        let state = load_any(raw, today()).unwrap();
        assert_eq!(state.categories[0].name, "时间线");
        assert_eq!(state.categories[1].name, "待办");
        assert_eq!(state.categories[2].name, "新记事");
    }

    #[test]
    fn backup_envelope_roundtrips_and_rejects_newer_versions() {
        let state = load_any(r#"[{"id":"a","type":"todo","name":"甲"}]"#, today()).unwrap();
        let backup = make_backup(&state, "2026-08-21T12:00", true).unwrap();
        assert!(backup.contains(BACKUP_FORMAT));
        let back = load_any(&backup, today()).unwrap();
        assert_eq!(back.categories.len(), 1);
        assert_eq!(back.categories[0].name, "甲");

        let too_new = format!(
            r#"{{"format":"{BACKUP_FORMAT}","version":{},"state":{{"categories":[]}}}}"#,
            SCHEMA_VERSION + 1
        );
        assert!(matches!(
            load_any(&too_new, today()),
            Err(MigrateError::TooNew(_))
        ));
    }

    #[test]
    fn errors_are_specific_instead_of_silently_ignored() {
        assert!(matches!(
            load_any("not json at all", today()),
            Err(MigrateError::NotJson(_))
        ));
        assert!(matches!(
            load_any(r#"{"hello":"world"}"#, today()),
            Err(MigrateError::Unrecognized)
        ));
        assert!(matches!(
            load_any("42", today()),
            Err(MigrateError::Unrecognized)
        ));
    }

    #[test]
    fn html_to_markdown_handles_the_prototype_seed_memo() {
        let html = "<h2>💡 工作笔记</h2><p>支持即时 Markdown：</p><ul><li>输入 <b># </b> ➔ 大标题</li>\
                    <li>输入 <b>-</b> ➔ 列表</li></ul><blockquote>✨ 选中文字唤起工具栏。</blockquote>";
        let md = html_to_markdown(html);
        assert!(md.starts_with("## 💡 工作笔记"), "{md}");
        assert!(md.contains("- 输入 **# ** ➔ 大标题"), "{md}");
        assert!(md.contains("> ✨ 选中文字唤起工具栏。"), "{md}");
        assert!(!md.contains('<'), "不应残留 HTML 标签：{md}");
        assert!(!md.contains("\n\n\n"), "空行应被压缩：{md:?}");
    }

    #[test]
    fn html_to_markdown_maps_inline_tags() {
        assert_eq!(html_to_markdown("<b>粗</b>"), "**粗**");
        assert_eq!(html_to_markdown("<strong>粗</strong>"), "**粗**");
        assert_eq!(html_to_markdown("<i>斜</i>"), "*斜*");
        assert_eq!(html_to_markdown("<em>斜</em>"), "*斜*");
        assert_eq!(html_to_markdown("<s>删</s>"), "~~删~~");
        assert_eq!(html_to_markdown("<del>删</del>"), "~~删~~");
        assert_eq!(html_to_markdown("<code>x</code>"), "`x`");
        assert_eq!(html_to_markdown("<u>下</u>"), "<u>下</u>");
        assert_eq!(html_to_markdown("a<br>b"), "a\nb");
        assert_eq!(html_to_markdown("<hr>"), "---");
    }

    #[test]
    fn html_to_markdown_decodes_entities_and_drops_unknown_tags() {
        assert_eq!(html_to_markdown("a &amp; b &lt;c&gt;"), "a & b <c>");
        assert_eq!(
            html_to_markdown(r#"<span class="x">纯文本</span>"#),
            "纯文本"
        );
        assert_eq!(
            html_to_markdown(r#"<img src="data:image/png;base64,AAA">图"#),
            "图"
        );
        assert_eq!(html_to_markdown("&unknown; x"), "&unknown; x");
    }

    #[test]
    fn html_to_markdown_numbers_ordered_lists() {
        let md = html_to_markdown("<ol><li>甲</li><li>乙</li><li>丙</li></ol>");
        assert_eq!(md, "1. 甲\n2. 乙\n3. 丙");
    }

    #[test]
    fn v3_state_passes_through_unchanged() {
        let mut state = AppState::default();
        state
            .categories
            .push(crate::models::Category::new(CategoryType::Todo, "甲", 3));
        state.categories[0]
            .todo_items
            .push(crate::models::TodoItem::new(
                "x",
                parse_flexible("2026-09-01T09:00"),
            ));
        let json = serde_json::to_string(&state).unwrap();
        let back = load_any(&json, today()).unwrap();
        assert_eq!(back.categories.len(), 1);
        assert_eq!(back.categories[0].theme_index, 3);
        assert_eq!(
            back.categories[0].todo_items[0].due_at,
            parse_flexible("2026-09-01T09:00")
        );
    }

    #[test]
    fn active_index_is_clamped_after_import() {
        let raw = r#"{"categories":[{"id":"a","type":"todo","name":"甲"}],"active_index":7}"#;
        let state = load_any(raw, today()).unwrap();
        assert_eq!(state.active_index, 0);
    }

    #[test]
    fn the_real_legacy_file_on_disk_migrates_cleanly() {
        let raw = r##"{
          "categories": [
            { "id": "cat-5", "cat_type": "secret", "name": "私密备忘",
              "tab_color": "#f43f5e", "theme_index": 6, "todo_items": [],
              "memo_text": "🔒 私密私人笔记：\n\n• 重要账号备用密码备忘",
              "memo_image_path": "", "password": "1234" },
            { "id": "cat-4", "cat_type": "todo", "name": "新待办便签",
              "tab_color": "#34d399", "theme_index": 3, "todo_items": [
                { "id": "td-adbf0a14", "text": "红黑功勋", "due_datetime": "today 18:00",
                  "completed": false, "is_pinned": false, "subtasks": [],
                  "subtasks_collapsed": false } ],
              "memo_text": "", "memo_image_path": "", "password": "1234" },
            { "id": "cat-5", "cat_type": "todo", "name": "新待办便签",
              "tab_color": "#a78bfa", "theme_index": 4, "todo_items": [],
              "memo_text": "", "memo_image_path": "", "password": "1234" }
          ],
          "active_index": 5, "is_pinned": false }"##;
        let state = load_any(raw, today()).unwrap();

        assert_eq!(state.categories.len(), 3);
        assert_eq!(state.active_index, 2);

        let ids: Vec<&str> = state.categories.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids[0], "cat-5");
        assert_ne!(ids[2], "cat-5");
        assert_eq!(
            ids.iter().collect::<std::collections::HashSet<_>>().len(),
            3
        );

        assert_eq!(
            state.categories[1].todo_items[0].due_at,
            parse_flexible("2026-08-21T18:00")
        );

        let secret = &state.categories[0];
        assert!(secret.has_pin() && secret.memo_text.is_empty());
        let json = serde_json::to_string(&state.sanitized_for_disk()).unwrap();
        assert!(!json.contains("\"1234\""));
        assert!(!json.contains("重要账号"));
        assert!(crate::crypto::open("1234", secret.secret.as_ref().unwrap())
            .unwrap()
            .contains("重要账号"));
        assert!(state.categories[1].secret.is_none());
        assert!(state.categories[2].secret.is_none());
    }
}
