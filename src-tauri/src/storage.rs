use crate::migrate;
use crate::models::{AppState, Category, CategoryType, Subtask, TodoItem, SCHEMA_VERSION};
use chrono::{Duration, NaiveDateTime};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum StorageError {
    Serialize(String),
    Io(String),
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageError::Serialize(e) => write!(f, "序列化失败：{e}"),
            StorageError::Io(e) => write!(f, "写入失败：{e}"),
        }
    }
}

impl std::error::Error for StorageError {}

pub fn get_storage_dir() -> PathBuf {
    if let Some(mut dir) = dirs::data_dir() {
        dir.push("ZenSticky");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

pub fn get_storage_path() -> PathBuf {
    get_storage_dir().join("zen_data.json")
}

pub fn images_dir() -> PathBuf {
    let dir = get_storage_dir().join("images");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub struct LoadOutcome {
    pub state: AppState,
    pub warning: Option<String>,
}

pub fn load_app_state(now: NaiveDateTime) -> LoadOutcome {
    let path = get_storage_path();
    if !path.exists() {
        return LoadOutcome {
            state: get_seed_state(now),
            warning: None,
        };
    }
    match fs::read_to_string(&path) {
        Ok(content) => match migrate::load_any(&content, now.date()) {
            Ok(mut state) => {
                if state.categories.is_empty() {
                    return LoadOutcome {
                        state: get_seed_state(now),
                        warning: None,
                    };
                }
                state.schema_version = SCHEMA_VERSION;
                state.clamp_active();
                LoadOutcome {
                    state,
                    warning: None,
                }
            }
            Err(e) => LoadOutcome {
                state: recover_or_seed(now, &mut format!("{e}")),
                warning: Some(format!("数据文件无法解析（{e}），已尝试回退到备份")),
            },
        },
        Err(e) => LoadOutcome {
            state: get_seed_state(now),
            warning: Some(format!("数据文件读取失败：{e}")),
        },
    }
}

fn recover_or_seed(now: NaiveDateTime, _why: &mut String) -> AppState {
    // 依次尝试两代备份。只保留一代时，「损坏 → 从备份恢复 → 首次保存」这条
    // 序列会正好把唯一可用的备份覆盖掉。
    for candidate in [backup_path(), previous_backup_path()] {
        if !candidate.exists() {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&candidate) {
            if let Ok(mut state) = migrate::load_any(&content, now.date()) {
                if !state.categories.is_empty() {
                    state.clamp_active();
                    return state;
                }
            }
        }
    }
    get_seed_state(now)
}

fn backup_path() -> PathBuf {
    get_storage_dir().join("zen_data.json.bak")
}

/// 上一代备份。
fn previous_backup_path() -> PathBuf {
    get_storage_dir().join("zen_data.json.bak.1")
}

fn temp_path() -> PathBuf {
    // 带上进程 id：固定的 .tmp 路径会让两个实例互相踩。
    get_storage_dir().join(format!("zen_data.json.{}.tmp", std::process::id()))
}

pub fn save_app_state(state: &AppState) -> Result<(), StorageError> {
    let json = serde_json::to_string_pretty(&state.sanitized_for_disk())
        .map_err(|e| StorageError::Serialize(e.to_string()))?;
    write_atomic(&get_storage_path(), &json)
}

/// 只有当现有文件本身可解析时，才把它轮转成备份。
///
/// 此前是无条件 `fs::copy`：主文件一旦损坏，这次保存就会把损坏内容盖到备份上，
/// 于是两个副本同时失效。
fn rotate_backups(current: &Path) {
    rotate_backups_at(current, &backup_path(), &previous_backup_path());
}

/// 显式接收三个路径的版本，便于在临时目录里测试。
fn rotate_backups_at(current: &Path, bak: &Path, prev: &Path) {
    let Ok(existing) = fs::read_to_string(current) else {
        return;
    };
    if serde_json::from_str::<serde_json::Value>(&existing).is_err() {
        return;
    }
    if bak.exists() {
        let _ = fs::copy(bak, prev);
    }
    let _ = fs::write(bak, existing.as_bytes());
}

fn write_atomic(path: &Path, contents: &str) -> Result<(), StorageError> {
    let tmp = temp_path();
    {
        let mut file = fs::File::create(&tmp).map_err(|e| StorageError::Io(e.to_string()))?;
        file.write_all(contents.as_bytes())
            .map_err(|e| StorageError::Io(e.to_string()))?;
        // rename 本身是原子的，但内容仍可能只在页缓存里。此时断电，落地的会是
        // 一个长度为 0 的文件 —— 原子性保住了，数据没保住。
        file.sync_all()
            .map_err(|e| StorageError::Io(e.to_string()))?;
    }
    if path.exists() {
        rotate_backups(path);
    }
    fs::rename(&tmp, path).map_err(|e| StorageError::Io(e.to_string()))
}

pub fn store_image(source: &Path) -> Result<PathBuf, StorageError> {
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let name = format!("{}.{}", crate::models::new_id("img"), ext);
    let dest = images_dir().join(name);
    fs::copy(source, &dest).map_err(|e| StorageError::Io(e.to_string()))?;
    Ok(dest)
}

pub fn delete_image(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let p = Path::new(path);
    if p.parent() != Some(images_dir().as_path()) {
        return false;
    }
    fs::remove_file(p).is_ok()
}

pub fn gc_images(live: &HashSet<String>) {
    let Ok(entries) = fs::read_dir(images_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !live.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub fn export_backup(state: &AppState, now: NaiveDateTime) -> Result<String, StorageError> {
    migrate::make_backup(state, &crate::datetime::to_iso(now))
        .map_err(|e| StorageError::Serialize(e.to_string()))
}

pub fn import_backup(raw: &str, now: NaiveDateTime) -> Result<AppState, String> {
    let mut state = migrate::load_any(raw, now.date()).map_err(|e| e.to_string())?;
    if state.categories.is_empty() {
        return Err("备份里没有任何分类".to_string());
    }
    state.schema_version = SCHEMA_VERSION;
    state.clamp_active();
    Ok(state)
}

fn at(now: NaiveDateTime, day_offset: i64, hour: u32, minute: u32) -> Option<NaiveDateTime> {
    (now.date() + Duration::days(day_offset)).and_hms_opt(hour, minute, 0)
}

fn sub(id_text: &str, completed: bool) -> Subtask {
    Subtask {
        id: crate::models::new_id("st"),
        text: id_text.to_string(),
        completed,
    }
}

fn seed_item(
    text: &str,
    due_at: Option<NaiveDateTime>,
    completed: bool,
    is_pinned: bool,
    subtasks: Vec<Subtask>,
) -> TodoItem {
    let mut item = TodoItem::new(text, due_at);
    item.completed = completed;
    item.is_pinned = is_pinned;
    item.subtasks = subtasks;
    item
}

pub fn get_seed_state(now: NaiveDateTime) -> AppState {
    let mut work = Category::new(CategoryType::Todo, "工作待办", 4);
    work.id = "zen-cat-1".to_string();
    work.todo_items = vec![
        seed_item(
            "向**部门主管**汇报~大客户跟进情况~与下阶段业务规划",
            at(now, 0, 18, 0),
            false,
            true,
            vec![
                sub("汇总三季度大客户签约与回款数据", true),
                sub("起草 Q4 重点拓展客户名录与策略 PPT", false),
                sub("同步市场部与设计团队物料排期", false),
            ],
        ),
        seed_item(
            "约见*江中地产雷总*确认~楼盘广告设计方案~",
            at(now, 0, 14, 30),
            false,
            false,
            Vec::new(),
        ),
        seed_item(
            "大区经理**老客户维护**知识培训与~视频答疑~ (重点考核)",
            at(now, 1, 10, 0),
            false,
            false,
            Vec::new(),
        ),
        seed_item(
            "已完成：复盘上周各大客户经理转化率与合同回款进度",
            at(now, -1, 12, 30),
            true,
            false,
            Vec::new(),
        ),
        seed_item(
            "本周团队~绩效方案~初步草拟并组织各小组讨论",
            at(now, 3, 16, 0),
            false,
            false,
            Vec::new(),
        ),
        seed_item(
            "梳理待分配的*潜在合作商*名单 (待定排期)",
            None,
            false,
            false,
            Vec::new(),
        ),
    ];

    let mut life = Category::new(CategoryType::Todo, "生活杂事", 1);
    life.id = "zen-cat-2".to_string();
    life.todo_items = vec![
        seed_item(
            "购买父母**体检套餐**并预约~专家门诊~",
            at(now, 0, 19, 30),
            false,
            true,
            vec![
                sub("对比三甲医院与专业体检机构项目", true),
                sub("电话确认心血管与胃肠镜专科号源", false),
            ],
        ),
        seed_item(
            "预约周末汽车*年检与常规保养*",
            at(now, 1, 9, 0),
            false,
            false,
            Vec::new(),
        ),
        seed_item(
            "本月末交纳~下季度物业费~与停车费",
            at(now, 8, 12, 0),
            false,
            false,
            Vec::new(),
        ),
        seed_item(
            "整理书房闲置数码产品 (待定)",
            None,
            false,
            false,
            Vec::new(),
        ),
    ];

    let mut timeline = Category::new(CategoryType::Timeline, "日程时间轴", 2);
    timeline.id = "zen-cat-3".to_string();
    timeline.timeline_period = "day".to_string();

    let mut notes = Category::new(CategoryType::Normal, "工作笔记", 3);
    notes.id = "zen-cat-4".to_string();
    notes.memo_text = concat!(
        "## 💡 工作笔记\n\n",
        "正文用 Markdown 源码保存，顶部可切换「源码 / 预览」：\n\n",
        "- `**粗体**`、`*斜体*`、`~~删除线~~`、`++下划线++`\n",
        "- `- ` 开头是无序列表，`1. ` 开头是有序列表\n",
        "- `## ` 开头是标题，单独一行 `---` 是分隔线\n",
        "- 选中文字后点格式按钮，只会包住选区\n\n",
        "> ✨ 图片通过下方按钮插入，删除时文件会一起清理。\n"
    )
    .to_string();

    let mut secret = Category::new(CategoryType::Secret, "私密备忘", 6);
    secret.id = "zen-cat-5".to_string();
    secret.memo_text = concat!(
        "## 🔒 私密备忘\n\n",
        "设置 PIN 后，这里的正文会用 Argon2id + XChaCha20-Poly1305 加密落盘：\n\n",
        "- 重要账号 / 备用密码备忘\n",
        "- 个人私密随笔与心得\n",
        "- 私密工作计划\n\n",
        "> ⚠️ PIN 只用于解密，不会被保存。忘记 PIN 则内容无法恢复。\n"
    )
    .to_string();

    AppState {
        schema_version: SCHEMA_VERSION,
        categories: vec![work, life, timeline, notes, secret],
        active_index: 0,
        is_pinned: false,
        window_geometry: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datetime::{classify, Bucket};

    /// 每个测试一个独立目录，避免并行执行时互相干扰。
    fn scratch_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("zen_sticky_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_corrupt_current_file_is_not_allowed_to_overwrite_a_good_backup() {
        // 此前每次保存都无条件把主文件 copy 成 .bak。主文件一旦损坏，
        // 这一次保存就会让两个副本同时失效。
        let dir = scratch_dir("rotate_corrupt");
        let current = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let prev = dir.join("data.json.bak.1");

        fs::write(&bak, r#"{"schema_version":3,"good":true}"#).unwrap();
        fs::write(&current, "{ 这不是合法 JSON").unwrap();

        rotate_backups_at(&current, &bak, &prev);

        assert_eq!(
            fs::read_to_string(&bak).unwrap(),
            r#"{"schema_version":3,"good":true}"#,
            "损坏的主文件不该被轮转进备份"
        );
    }

    #[test]
    fn a_valid_current_file_rotates_into_two_generations() {
        let dir = scratch_dir("rotate_valid");
        let current = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let prev = dir.join("data.json.bak.1");

        fs::write(&bak, r#"{"gen":1}"#).unwrap();
        fs::write(&current, r#"{"gen":2}"#).unwrap();

        rotate_backups_at(&current, &bak, &prev);

        assert_eq!(fs::read_to_string(&bak).unwrap(), r#"{"gen":2}"#);
        assert_eq!(
            fs::read_to_string(&prev).unwrap(),
            r#"{"gen":1}"#,
            "上一代备份必须保住：恢复之后的首次保存不该吃掉唯一可用副本"
        );
    }

    #[test]
    fn rotating_without_an_existing_backup_just_creates_one() {
        let dir = scratch_dir("rotate_first");
        let current = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let prev = dir.join("data.json.bak.1");

        fs::write(&current, r#"{"gen":1}"#).unwrap();
        rotate_backups_at(&current, &bak, &prev);

        assert_eq!(fs::read_to_string(&bak).unwrap(), r#"{"gen":1}"#);
        assert!(!prev.exists());
    }

    fn now() -> NaiveDateTime {
        crate::datetime::parse_flexible("2026-08-21T09:00").unwrap()
    }

    #[test]
    fn seed_uses_absolute_time_not_relative_words() {
        let state = get_seed_state(now());
        let all: Vec<&TodoItem> = state
            .categories
            .iter()
            .flat_map(|c| &c.todo_items)
            .collect();
        assert_eq!(all.len(), 10);
        let json = serde_json::to_string(&state).unwrap();
        for word in ["today", "tomorrow", "yesterday", "weekend", "overdue"] {
            assert!(
                !json.contains(word),
                "种子数据里不该出现相对词 {word}：{json}"
            );
        }
        assert!(json.contains("\"due_at\":\"2026-08-21T18:00\""), "{json}");
    }

    #[test]
    fn seed_buckets_land_where_the_prototype_intended() {
        let n = now();
        let work = &get_seed_state(n).categories[0];
        assert_eq!(classify(work.todo_items[1].due_at, false, n), Bucket::Today);
        assert_eq!(
            classify(work.todo_items[2].due_at, false, n),
            Bucket::Tomorrow
        );
        let done = &work.todo_items[3];
        assert!(done.completed);
        assert_ne!(classify(done.due_at, done.completed, n), Bucket::Overdue);
        assert_eq!(
            classify(work.todo_items[5].due_at, false, n),
            Bucket::Someday
        );
    }

    #[test]
    fn seed_ships_no_default_pin() {
        let state = get_seed_state(now());
        let secret = state
            .categories
            .iter()
            .find(|c| c.cat_type == CategoryType::Secret)
            .unwrap();
        assert!(!secret.has_pin(), "私密分类不应预置 PIN");
        let json = serde_json::to_string(&state).unwrap();
        assert!(!json.contains("1234"));
    }

    #[test]
    fn seed_category_names_carry_no_icon_prefix() {
        for cat in get_seed_state(now()).categories {
            assert!(!cat.name.starts_with(cat.cat_type.icon()), "{}", cat.name);
            assert_eq!(cat.name.trim(), cat.name);
        }
    }

    #[test]
    fn backup_round_trips_through_the_versioned_envelope() {
        let n = now();
        let state = get_seed_state(n);
        let raw = export_backup(&state, n).unwrap();
        assert!(raw.contains("zen_sticky_backup"));
        let back = import_backup(&raw, n).unwrap();
        assert_eq!(back.categories.len(), state.categories.len());
        assert_eq!(
            back.categories[0].todo_items[0].due_at,
            state.categories[0].todo_items[0].due_at
        );
        assert_eq!(back.categories[0].todo_items[0].subtasks.len(), 3);
    }

    #[test]
    fn import_failures_are_reported_instead_of_silently_ignored() {
        let n = now();
        assert!(import_backup("not json at all", n).is_err());
        assert!(import_backup("{}", n).is_err());
        assert!(import_backup(r#"{"categories":[]}"#, n).is_err());
        let too_new = format!(
            r#"{{"format":"{}","version":{},"state":{{"categories":[]}}}}"#,
            migrate::BACKUP_FORMAT,
            SCHEMA_VERSION + 1
        );
        assert!(import_backup(&too_new, n).is_err());
    }

    #[test]
    fn importing_a_prototype_export_keeps_items_and_times() {
        let raw = r#"[
            {"id":"zen-cat-1","type":"todo","name":"工作待办","theme":{"id":"lavender"},
             "isCompletedCollapsed":true,
             "todoItems":[
               {"id":"td1","text":"汇报","dueDatetime":"2026-08-21T18:00","isPinned":true,
                "subtasks":[{"id":"st1","text":"数据","completed":true}]},
               {"id":"td6","text":"待定","dueDatetime":"","completed":false}]},
            {"id":"zen-cat-3","type":"timeline","name":"◷ 日程时间轴",
             "timelinePeriodScope":"day","todoItems":[]}
        ]"#;
        let state = import_backup(raw, now()).unwrap();
        assert_eq!(state.categories.len(), 2);
        let work = &state.categories[0];
        assert!(work.is_completed_collapsed);
        assert_eq!(work.theme_index, 4);
        assert_eq!(work.todo_items.len(), 2);
        assert!(work.todo_items[0].is_pinned);
        assert_eq!(work.todo_items[0].subtasks.len(), 1);
        assert_eq!(
            work.todo_items[0].due_at,
            crate::datetime::parse_flexible("2026-08-21T18:00")
        );
        assert_eq!(work.todo_items[1].due_at, None);
        assert_eq!(state.categories[1].name, "日程时间轴");
        assert_eq!(state.categories[1].timeline_period, "day");
    }

    #[test]
    fn delete_image_refuses_paths_outside_the_image_dir() {
        assert!(!delete_image(""));
        assert!(!delete_image("C:/Windows/System32/notepad.exe"));
    }

    #[test]
    fn prototype_export_survives_a_full_round_trip() {
        let n = now();
        let prototype = r#"[
            {"id":"zen-cat-1","type":"todo","name":"工作待办","themeIndex":1,
              "isCompletedCollapsed":true,
              "todoItems":[
                {"id":"td1","text":"向**部门主管**汇报~进度~","dueDatetime":"2026-09-30T18:00",
                 "isPinned":true,"completed":false,"isSubtasksCollapsed":true,
                 "subtasks":[{"id":"st1","text":"整理数据","completed":true},
                             {"id":"st2","text":"做图","completed":false}]},
                {"id":"td2","text":"已完成的","dueDatetime":"2026-08-20T12:30","completed":true,
                 "subtasks":[]},
                {"id":"td3","text":"待定项","dueDatetime":"","subtasks":[]}]},
             {"id":"zen-cat-2","type":"normal","name":"工作笔记",
              "memoHtml":"<div><b>要点</b></div><div>普通一行</div>","todoItems":[]},
             {"id":"zen-cat-3","type":"timeline","name":"◷ 日程时间轴",
              "timelinePeriodScope":"week","todoItems":[]}
         ]"#;

        let first = import_backup(prototype, n).unwrap();
        let exported = export_backup(&first, n).unwrap();
        let second = import_backup(&exported, n).unwrap();

        assert_eq!(second.schema_version, SCHEMA_VERSION);
        assert_eq!(
            serde_json::to_string(&second).unwrap(),
            serde_json::to_string(&first).unwrap(),
            "v3 信封的往返必须逐字段无损"
        );

        let counts: Vec<usize> = second
            .categories
            .iter()
            .map(|c| c.todo_items.len())
            .collect();
        assert_eq!(counts, vec![3, 0, 0]);
        let work = &second.categories[0];
        assert_eq!(
            work.todo_items.iter().map(|i| i.due_at).collect::<Vec<_>>(),
            vec![
                crate::datetime::parse_flexible("2026-09-30T18:00"),
                crate::datetime::parse_flexible("2026-08-20T12:30"),
                None,
            ]
        );
        assert_eq!(work.todo_items[0].text, "向**部门主管**汇报~进度~");
        assert!(work.todo_items[0].is_pinned && work.todo_items[0].subtasks_collapsed);
        assert_eq!(work.todo_items[0].subtasks.len(), 2);
        assert!(work.is_completed_collapsed);
        assert_eq!(work.theme_index, 1);
        assert_eq!(second.categories[1].memo_text, "**要点**\n\n普通一行");
        assert_eq!(second.categories[2].timeline_period, "week");
        assert_eq!(second.categories[2].name, "日程时间轴");
    }
}
