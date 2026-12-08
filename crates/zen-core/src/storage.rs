use crate::migrate;
use crate::models::{AppState, Category, CategoryType, Subtask, TodoItem, SCHEMA_VERSION};
use chrono::{Duration, Local, NaiveDate, NaiveDateTime};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
// chrono::Duration 已经占了这个名字，这里的间隔是单调时钟上的时长，两者不是一回事。
use std::time::{Duration as StdDuration, Instant};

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
            Err(e) => {
                let (state, recovery) = recover_or_seed(now);
                LoadOutcome {
                    state,
                    warning: Some(recovery_warning(&format!("{e}"), recovery)),
                }
            }
        },
        Err(e) => LoadOutcome {
            state: get_seed_state(now),
            warning: Some(format!("数据文件读取失败：{e}")),
        },
    }
}

/// 损坏恢复的结局。
///
/// 「从备份恢复成功」和「备份也用不上，现在看到的是一份默认示例」对用户是两件完全
/// 不同的事，必须能分开说。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recovery {
    /// 从第 n 代备份恢复：0 是最近一代（.bak），1 是上一代（.bak.1）。
    FromBackup(usize),
    /// 两代备份都用不上，退回种子数据。
    Seeded,
}

/// 依次尝试给定的备份文件，返回第一个真能加载的，以及它是第几代。
///
/// 判据必须和 is_recoverable 一致：load_any 能加载且分类非空。路径做成参数是为了
/// 能在临时目录里测 —— 真实路径来自 get_storage_dir()。
fn recover_from(candidates: &[PathBuf], now: NaiveDateTime) -> Option<(AppState, usize)> {
    for (generation, candidate) in candidates.iter().enumerate() {
        if !candidate.exists() {
            continue;
        }
        let Ok(content) = fs::read_to_string(candidate) else {
            continue;
        };
        let Ok(mut state) = migrate::load_any(&content, now.date()) else {
            continue;
        };
        if state.categories.is_empty() {
            continue;
        }
        state.clamp_active();
        return Some((state, generation));
    }
    None
}

fn recover_or_seed(now: NaiveDateTime) -> (AppState, Recovery) {
    // 依次尝试两代备份。只保留一代时，「损坏 → 从备份恢复 → 首次保存」这条
    // 序列会正好把唯一可用的备份覆盖掉。
    match recover_from(&[backup_path(), previous_backup_path()], now) {
        Some((state, generation)) => (state, Recovery::FromBackup(generation)),
        None => (get_seed_state(now), Recovery::Seeded),
    }
}

/// 损坏恢复的告警文案。
///
/// 此前不论结局如何都只说「已尝试回退到备份」：恢复成功与「你的数据没了，这是一份
/// 默认示例」在界面上一模一样，而后者是用户必须立刻知道、且可能还来得及去找原文件的。
fn recovery_warning(parse_error: &str, recovery: Recovery) -> String {
    match recovery {
        Recovery::FromBackup(0) => {
            format!("数据文件无法解析（{parse_error}），已从最近一次备份恢复")
        }
        Recovery::FromBackup(_) => {
            format!("数据文件无法解析（{parse_error}），最近一次备份也用不上，已从上一代备份恢复")
        }
        Recovery::Seeded => {
            format!("数据文件无法解析（{parse_error}），两代备份都用不上，已重置为默认数据")
        }
    }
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

/// 只有当现有文件真的能被加载时，才把它轮转成备份。
///
/// 最早是无条件 `fs::copy`：主文件一旦损坏，这次保存就会把损坏内容盖到备份上，
/// 于是两个副本同时失效。后来收紧成「是合法 JSON 就轮转」，但这个判据仍然太宽 ——
/// `{"schema_version":99}`、结构不符、分类为空的文件都是合法 JSON，
/// `migrate::load_any` 却加载不了。这种文件照样轮得进来，两次保存就把两代备份
/// 都换成 `recover_or_seed` 会拒收的内容，最后一份好副本反而被销毁 —— 正是这套
/// 轮转本来要防的失效模式。
///
/// 现在的判据和恢复路径逐字一致：`load_any` 能加载且分类非空。
fn rotate_backups(current: &Path) -> bool {
    rotate_backups_at(
        current,
        &backup_path(),
        &previous_backup_path(),
        Local::now().naive_local().date(),
    )
}

/// 显式接收三个路径与基准日期的版本，便于在临时目录里测试。
///
/// 返回是否真的轮转了 —— 调用方要靠它决定该不该刷新「上次轮转时间」。
fn rotate_backups_at(current: &Path, bak: &Path, prev: &Path, today: NaiveDate) -> bool {
    let Ok(existing) = fs::read_to_string(current) else {
        return false;
    };
    if !is_recoverable(&existing, today) {
        return false;
    }
    if bak.exists() {
        let _ = fs::copy(bak, prev);
    }
    fs::write(bak, existing.as_bytes()).is_ok()
}

/// 两次备份轮转之间的最小间隔。
///
/// 轮转不便宜：读一遍现有文件、跑一次完整的 `migrate::load_any` 判断可恢复性、再复制
/// 加写入。此前**每次保存**都做一遍 —— 编辑私密正文时就是每 600ms 一次。
///
/// 而且每次都轮转还有个更糟的后果：两代备份都只有几秒钟的历史。真出了问题（写坏、
/// 逻辑 bug 清空了数据），三份副本是同一时刻的同一份坏内容，备份等于不存在。隔一段
/// 时间才轮转，既省掉大部分开销，也让 .bak 真的比主文件旧一截。
const BACKUP_MIN_INTERVAL: StdDuration = StdDuration::from_secs(300);

/// 上一次真正轮转的时刻。`None` = 本次运行还没轮转过。
static LAST_ROTATION: Mutex<Option<Instant>> = Mutex::new(None);

/// 这次保存该不该顺手轮转备份。
fn rotation_is_due(last: Option<Instant>, now: Instant, min_interval: StdDuration) -> bool {
    match last {
        // 启动后第一次保存一定轮转：此刻的主文件正是「本次运行动手之前」的样子，
        // 是最值得留下来的那个版本。
        None => true,
        Some(prev) => now.saturating_duration_since(prev) >= min_interval,
    }
}

/// 这份内容将来能不能被 `recover_or_seed` 真正用上。
///
/// 判据必须和 `recover_or_seed` 的接受条件保持一致，否则轮进去的是一份恢复时
/// 会被拒收的「备份」，占掉一代额度却救不了任何东西。
fn is_recoverable(content: &str, today: NaiveDate) -> bool {
    match migrate::load_any(content, today) {
        Ok(state) => !state.categories.is_empty(),
        Err(_) => false,
    }
}

/// 串行化进程内的原子落盘，避免并发异步命令互相踩 `.tmp` 或竞争轮转备份。
static WRITE_LOCK: Mutex<()> = Mutex::new(());

fn write_atomic(path: &Path, contents: &str) -> Result<(), StorageError> {
    let _write_guard = WRITE_LOCK.lock().unwrap();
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
        let mut last = LAST_ROTATION.lock().unwrap();
        if rotation_is_due(*last, Instant::now(), BACKUP_MIN_INTERVAL) && rotate_backups(path) {
            // 只在真轮转成功时记时间：主文件当下不可恢复时什么都没做，
            // 记上时间会把接下来五分钟内本该做的轮转一起挡掉。
            *last = Some(Instant::now());
        }
    }
    fs::rename(&tmp, path).map_err(|e| StorageError::Io(e.to_string()))?;
    // 内容 sync 过了，「新名字」却还只在目录项的缓存里：此刻断电，重启后可能看到
    // 的仍是轮转前的旧文件。补一次目录 fsync 把这条改名本身也钉在盘上。
    // Windows 不能用 File::open 打开目录（NTFS 的改名本身走日志），所以只在 unix
    // 上做；失败不上报 —— 数据已经落盘，这一步只影响改名的持久性。
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(handle) = fs::File::open(dir) {
            let _ = handle.sync_all();
        }
    }
    Ok(())
}

pub fn export_backup(
    state: &AppState,
    now: NaiveDateTime,
    include_secrets: bool,
) -> Result<String, StorageError> {
    migrate::make_backup(state, &crate::datetime::to_iso(now), include_secrets)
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
        "> ✨ 选中文字后点击格式按钮即可快捷应用格式。\n"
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
        settings: crate::settings::UiSettings::default(),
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

    /// 一份真的能被 load_any 加载的文件内容，用首个分类名区分代际。
    ///
    /// 每次调用都会生成新的随机 id，所以断言时必须复用同一个返回值，不能再调一次。
    fn loadable(tag: &str) -> String {
        let mut state = get_seed_state(now());
        state.categories[0].name = tag.to_string();
        serde_json::to_string(&state).unwrap()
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

        rotate_backups_at(&current, &bak, &prev, now().date());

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

        let gen1 = loadable("第一代");
        let gen2 = loadable("第二代");
        fs::write(&bak, &gen1).unwrap();
        fs::write(&current, &gen2).unwrap();

        rotate_backups_at(&current, &bak, &prev, now().date());

        assert_eq!(fs::read_to_string(&bak).unwrap(), gen2);
        assert_eq!(
            fs::read_to_string(&prev).unwrap(),
            gen1,
            "上一代备份必须保住：恢复之后的首次保存不该吃掉唯一可用副本"
        );
    }

    #[test]
    fn rotating_without_an_existing_backup_just_creates_one() {
        let dir = scratch_dir("rotate_first");
        let current = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let prev = dir.join("data.json.bak.1");

        let only = loadable("唯一一代");
        fs::write(&current, &only).unwrap();
        rotate_backups_at(&current, &bak, &prev, now().date());

        assert_eq!(fs::read_to_string(&bak).unwrap(), only);
        assert!(!prev.exists());
    }

    #[test]
    fn valid_json_that_cannot_be_loaded_is_not_allowed_to_rotate_either() {
        // 这是修掉的那个洞：判据是「是合法 JSON」而不是「能加载」。下面三种内容
        // 全是合法 JSON，load_any 一个都吃不下；放它们轮进来，两次保存就把两代
        // 备份都换成恢复时会被拒收的垃圾，最后一份好副本被销毁。
        let good = loadable("唯一的好副本");
        for (tag, poison) in [
            ("too_new", r#"{"schema_version":9999,"categories":[]}"#),
            ("wrong_shape", r#"{"完全不是这个结构":[1,2,3]}"#),
            ("no_categories", r#"{"schema_version":3,"categories":[]}"#),
        ] {
            let dir = scratch_dir(&format!("rotate_unloadable_{tag}"));
            let current = dir.join("data.json");
            let bak = dir.join("data.json.bak");
            let prev = dir.join("data.json.bak.1");

            fs::write(&bak, &good).unwrap();
            fs::write(&current, poison).unwrap();

            rotate_backups_at(&current, &bak, &prev, now().date());

            assert_eq!(
                fs::read_to_string(&bak).unwrap(),
                good,
                "{tag}：加载不了的文件不该顶掉好备份"
            );
            assert!(!prev.exists(), "{tag}：也不该白占一代额度");
        }
    }

    #[test]
    fn the_rotation_guard_accepts_exactly_what_recovery_accepts() {
        // 两边判据一旦漂移，就会轮进一份恢复时用不上的「备份」。
        let today = now().date();
        assert!(is_recoverable(&loadable("好文件"), today));
        assert!(!is_recoverable(
            r#"{"schema_version":3,"categories":[]}"#,
            today
        ));
        assert!(!is_recoverable("{ 这不是合法 JSON", today));
        assert!(!is_recoverable("", today));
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
        let raw = export_backup(&state, n, true).unwrap();
        assert!(raw.contains("zen_sticky_backup"));
        let back = import_backup(&raw, n).unwrap();
        assert_eq!(back.categories.len(), state.categories.len());
        assert_eq!(
            back.categories[0].todo_items[0].due_at,
            state.categories[0].todo_items[0].due_at
        );
        assert_eq!(back.categories[0].todo_items[0].subtasks.len(), 3);
    }

    /// 带一条已设 PIN 的私密便签的状态。
    fn state_with_a_secret(n: NaiveDateTime) -> (AppState, String) {
        let mut state = get_seed_state(n);
        let sealed = crate::crypto::seal("私密口令", "银行卡尾号 1234").unwrap();
        let ciphertext = sealed.ciphertext.clone();
        // 用种子里那条私密便签，别另起一条：迁移会把重复的私密分类降级成普通分类。
        let cat = state
            .categories
            .iter_mut()
            .find(|c| c.cat_type == CategoryType::Secret)
            .expect("种子数据里应该有一条私密便签");
        cat.secret = Some(sealed);
        (state, ciphertext)
    }

    #[test]
    fn a_default_export_leaves_the_secret_envelope_behind() {
        // 备份常常落在下载目录或网盘里，而离线爆破不受 unlock_secret 的冷却限制。
        // 不勾选就不该带走这份材料。
        let n = now();
        let (state, ciphertext) = state_with_a_secret(n);

        let raw = export_backup(&state, n, false).unwrap();
        assert!(
            !raw.contains(&ciphertext),
            "默认导出把密文一起带走了：\n{raw}"
        );
        assert!(raw.contains("\"includes_secrets\": false"));

        let back = import_backup(&raw, n).unwrap();
        let secret_cat = back
            .categories
            .iter()
            .find(|c| c.cat_type == CategoryType::Secret)
            .expect("私密便签本身仍应在备份里，只是没有内容");
        assert!(secret_cat.secret.is_none());
    }

    #[test]
    fn an_opt_in_export_still_round_trips_the_envelope() {
        // 勾选之后必须是真能用的备份：导回来还得能用原 PIN 打开。
        let n = now();
        let (state, ciphertext) = state_with_a_secret(n);

        let raw = export_backup(&state, n, true).unwrap();
        assert!(raw.contains(&ciphertext));
        assert!(raw.contains("\"includes_secrets\": true"));

        let back = import_backup(&raw, n).unwrap();
        let sealed = back
            .categories
            .iter()
            .find_map(|c| c.secret.as_ref())
            .expect("勾选导出的备份里必须有信封");
        assert_eq!(
            crate::crypto::open("私密口令", sealed).unwrap(),
            "银行卡尾号 1234"
        );
    }

    #[test]
    fn dropping_the_secret_changes_nothing_else() {
        // 开关只该影响密文信封本身，不该顺手改掉待办、正文或分类顺序。
        let n = now();
        let (state, _) = state_with_a_secret(n);

        let with = import_backup(&export_backup(&state, n, true).unwrap(), n).unwrap();
        let without = import_backup(&export_backup(&state, n, false).unwrap(), n).unwrap();

        assert_eq!(with.categories.len(), without.categories.len());
        for (a, b) in with.categories.iter().zip(&without.categories) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.name, b.name);
            assert_eq!(a.cat_type, b.cat_type);
            assert_eq!(a.theme_index, b.theme_index);
            assert_eq!(a.todo_items.len(), b.todo_items.len());
            // 私密便签的 memo_text 是个例外，见下面那个测试。
            if a.cat_type != CategoryType::Secret {
                assert_eq!(a.memo_text, b.memo_text);
            }
        }
    }

    #[test]
    fn a_backup_without_secrets_comes_back_as_an_unset_secret_note() {
        // 这就是关掉开关要付的代价，得说清楚：导回来那条私密便签没有内容、也没有 PIN，
        // 界面会回到「设置 PIN」那一屏。import 只在有信封时才清 memo_text，所以没信封
        // 时那段占位说明文字会留着 —— 首次设置 PIN 时它会被一起封进密文。
        let n = now();
        let (state, _) = state_with_a_secret(n);
        let raw = export_backup(&state, n, false).unwrap();

        let back = import_backup(&raw, n).unwrap();
        let cat = back
            .categories
            .iter()
            .find(|c| c.cat_type == CategoryType::Secret)
            .unwrap();
        assert!(!cat.has_pin(), "没有信封就不该显示成已设 PIN");
        assert!(cat.unlocked_text.is_none());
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
        let exported = export_backup(&first, n, true).unwrap();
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

    #[test]
    fn the_first_save_rotates_then_rotation_backs_off() {
        let base = Instant::now();
        let min = StdDuration::from_secs(300);
        // 启动后第一次保存：主文件还是「动手之前」的样子，必须留一份。
        assert!(rotation_is_due(None, base, min));
        // 连打字带来的高频保存不该每次都轮转。
        assert!(!rotation_is_due(Some(base), base, min));
        assert!(!rotation_is_due(
            Some(base),
            base + StdDuration::from_secs(299),
            min
        ));
        assert!(rotation_is_due(
            Some(base),
            base + StdDuration::from_secs(300),
            min
        ));
    }

    #[test]
    fn rotation_reports_whether_it_actually_happened() {
        // 主文件不可恢复时轮转会跳过 —— 这种情况不能被记成「刚轮转过」，否则接下来
        // 五分钟内真正该留的那次轮转会被时间闸一起挡掉。
        let dir = scratch_dir("rotate_reports");
        let current = dir.join("data.json");
        let bak = dir.join("data.json.bak");
        let prev = dir.join("data.json.bak.1");

        fs::write(&current, "{ 这不是 json").unwrap();
        assert!(!rotate_backups_at(&current, &bak, &prev, now().date()));
        assert!(!bak.exists());

        fs::write(&current, loadable("好文件")).unwrap();
        assert!(rotate_backups_at(&current, &bak, &prev, now().date()));
        assert!(bak.exists());
    }

    #[test]
    fn recovery_reports_which_generation_it_fell_back_to() {
        let dir = scratch_dir("recover_gen");
        let bak = dir.join("data.json.bak");
        let prev = dir.join("data.json.bak.1");
        let newest = loadable("最近一代");
        let older = loadable("上一代");
        fs::write(&bak, &newest).unwrap();
        fs::write(&prev, &older).unwrap();

        // 两代都在：用最近的，并且说得出用的是哪一代。
        let (state, generation) = recover_from(&[bak.clone(), prev.clone()], now()).unwrap();
        assert_eq!(generation, 0);
        assert_eq!(state.categories[0].name, "最近一代");

        // 最近一代也坏了：不能停在这里报「已恢复」，得继续往下找。
        fs::write(&bak, "{ 这不是 json").unwrap();
        let (state, generation) = recover_from(&[bak.clone(), prev.clone()], now()).unwrap();
        assert_eq!(generation, 1);
        assert_eq!(state.categories[0].name, "上一代");

        // 两代都用不上：调用方必须能区分「没恢复」而不是拿到一份空数据。
        fs::write(&prev, "").unwrap();
        assert!(recover_from(&[bak, prev], now()).is_none());
    }

    #[test]
    fn the_warning_does_not_claim_a_recovery_that_did_not_happen() {
        // 此前三种结局共用一句「已尝试回退到备份」：数据被换成默认示例时，
        // 用户从界面上看不出自己的便签已经不在了。
        let from_newest = recovery_warning("bad json", Recovery::FromBackup(0));
        let from_older = recovery_warning("bad json", Recovery::FromBackup(1));
        let seeded = recovery_warning("bad json", Recovery::Seeded);

        assert!(
            from_newest.contains("已从最近一次备份恢复"),
            "{from_newest}"
        );
        assert!(from_older.contains("上一代备份"), "{from_older}");
        assert!(seeded.contains("已重置为默认数据"), "{seeded}");
        assert!(!seeded.contains("恢复"), "重置不能说成恢复：{seeded}");
        // 解析错误本身仍要带上，否则用户没有任何线索能判断是不是自己改坏了文件。
        for w in [&from_newest, &from_older, &seeded] {
            assert!(w.contains("bad json"), "{w}");
        }
    }
}
