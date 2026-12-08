use crate::crypto::SecretBox;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

/// 当前落盘格式版本。变更时务必在 `migrate.rs` 里补一条升级路径。
pub const SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CategoryType {
    Todo,
    Timeline,
    Normal,
    Secret,
}

impl CategoryType {
    pub fn key(self) -> &'static str {
        match self {
            CategoryType::Todo => "todo",
            CategoryType::Timeline => "timeline",
            CategoryType::Normal => "normal",
            CategoryType::Secret => "secret",
        }
    }

    pub fn from_key(key: &str) -> CategoryType {
        match key {
            "timeline" => CategoryType::Timeline,
            "normal" => CategoryType::Normal,
            "secret" => CategoryType::Secret,
            _ => CategoryType::Todo,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            CategoryType::Todo => "☑",
            CategoryType::Timeline => "◷",
            CategoryType::Normal => "✎",
            CategoryType::Secret => "⌂",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            CategoryType::Todo => "待办",
            CategoryType::Timeline => "时间线",
            CategoryType::Normal => "记事",
            CategoryType::Secret => "私密",
        }
    }

    pub fn default_name(self) -> &'static str {
        match self {
            CategoryType::Todo => "新待办",
            CategoryType::Timeline => "日程时间轴",
            CategoryType::Normal => "新记事",
            CategoryType::Secret => "私密备忘",
        }
    }

    pub fn is_unique(self) -> bool {
        matches!(self, CategoryType::Timeline | CategoryType::Secret)
    }

    pub const ALL: [CategoryType; 4] = [
        CategoryType::Todo,
        CategoryType::Timeline,
        CategoryType::Normal,
        CategoryType::Secret,
    ];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Subtask {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoItem {
    pub id: String,
    pub text: String,
    #[serde(default, with = "opt_datetime")]
    pub due_at: Option<NaiveDateTime>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub subtasks: Vec<Subtask>,
    #[serde(default)]
    pub subtasks_collapsed: bool,
}

impl TodoItem {
    pub fn new(text: impl Into<String>, due_at: Option<NaiveDateTime>) -> Self {
        TodoItem {
            id: new_id("td"),
            text: text.into(),
            due_at,
            completed: false,
            is_pinned: false,
            subtasks: Vec::new(),
            subtasks_collapsed: false,
        }
    }

    pub fn subtasks_done(&self) -> usize {
        self.subtasks.iter().filter(|s| s.completed).count()
    }
}

mod opt_datetime {
    use chrono::NaiveDateTime;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        value: &Option<NaiveDateTime>,
        ser: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(dt) => ser.serialize_str(&crate::datetime::to_iso(*dt)),
            None => ser.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        de: D,
    ) -> Result<Option<NaiveDateTime>, D::Error> {
        let raw = Option::<String>::deserialize(de)?;
        Ok(raw.as_deref().and_then(crate::datetime::parse_flexible))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub cat_type: CategoryType,
    pub name: String,
    #[serde(default)]
    pub is_hidden: bool,
    #[serde(default)]
    pub theme_index: usize,
    #[serde(default)]
    pub todo_items: Vec<TodoItem>,
    #[serde(default)]
    pub is_completed_collapsed: bool,
    #[serde(default)]
    pub memo_text: String,
    #[serde(default)]
    pub memo_image_path: String,
    #[serde(default = "scope_all")]
    pub timeline_scope: String,
    #[serde(default = "period_all")]
    pub timeline_period: String,
    #[serde(default)]
    pub secret: Option<SecretBox>,
    /// 「是否已设 PIN」的派生标记，只在发往前端的快照里填充（见 AppState::for_ipc）。
    /// 落盘时它没有意义，加载时一律重新计算，所以不参与反序列化。
    #[serde(default, skip_deserializing)]
    pub pin_is_set: bool,
    /// 「本次会话是否已解锁」的派生标记，同样只在 IPC 快照里填充。
    ///
    /// 前端此前用 `unlocked_text !== undefined` 判断解锁态，但那个字段是
    /// `serde(skip)`，任何快照里都没有它 —— 只由前端在 unlock 返回后自己挂上去。
    /// 于是切分类、换主题、撤销等任何重新赋值状态的操作都会把它冲掉，界面弹回
    /// 锁屏而后端会话仍然是解锁的。解锁态的权威在后端，就该由后端下发。
    #[serde(default, skip_deserializing)]
    pub is_unlocked: bool,
    #[serde(skip)]
    pub unlocked_text: Option<String>,
    #[serde(skip)]
    pub session_pin: Option<String>,
}

fn scope_all() -> String {
    "all".to_string()
}

fn period_all() -> String {
    "all".to_string()
}

impl Category {
    pub fn new(cat_type: CategoryType, name: impl Into<String>, theme_index: usize) -> Self {
        Category {
            id: new_id("cat"),
            cat_type,
            name: name.into(),
            is_hidden: false,
            theme_index,
            todo_items: Vec::new(),
            is_completed_collapsed: false,
            memo_text: String::new(),
            memo_image_path: String::new(),
            timeline_scope: scope_all(),
            timeline_period: period_all(),
            secret: None,
            pin_is_set: false,
            is_unlocked: false,
            unlocked_text: None,
            session_pin: None,
        }
    }

    pub fn palette(&self) -> &'static PaletteDef {
        &PALETTES[self.theme_index % PALETTES.len()]
    }

    pub fn has_pin(&self) -> bool {
        self.secret.is_some()
    }

    pub fn lock(&mut self) {
        use zeroize::Zeroize;
        if let Some(mut text) = self.unlocked_text.take() {
            text.zeroize();
        }
        if let Some(mut pin) = self.session_pin.take() {
            pin.zeroize();
        }
    }

    pub fn visible_memo(&self) -> &str {
        match self.cat_type {
            CategoryType::Secret => self.unlocked_text.as_deref().unwrap_or(""),
            _ => &self.memo_text,
        }
    }

    pub fn pending_count(&self) -> usize {
        self.todo_items.iter().filter(|i| !i.completed).count()
    }

    pub fn done_count(&self) -> usize {
        self.todo_items.iter().filter(|i| i.completed).count()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Geometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub active_index: usize,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub window_geometry: Option<Geometry>,
    #[serde(default)]
    pub settings: crate::settings::UiSettings,
}

fn default_schema_version() -> u32 {
    SCHEMA_VERSION
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            schema_version: SCHEMA_VERSION,
            categories: Vec::new(),
            active_index: 0,
            is_pinned: false,
            window_geometry: None,
            settings: crate::settings::UiSettings::default(),
        }
    }
}

impl AppState {
    pub fn clamp_active(&mut self) {
        if self.categories.is_empty() {
            self.active_index = 0;
            return;
        }
        if self.active_index >= self.categories.len() {
            self.active_index = self.categories.len() - 1;
        }
        // 标签栏只渲染 !is_hidden 的分类。active_index 停在隐藏分类上时，内容区显示的
        // 是一个标签栏里根本不存在的分类：用户点不到它，也退不出来。删掉某个可见分类
        // 之后 clamp 正好落到相邻的隐藏分类上，就会走到这一步。
        if self.categories[self.active_index].is_hidden {
            if let Some(first_visible) = self.categories.iter().position(|c| !c.is_hidden) {
                self.active_index = first_visible;
            }
        }
    }

    /// 标签栏上真正渲染得出来的分类数量。
    pub fn visible_count(&self) -> usize {
        self.categories.iter().filter(|c| !c.is_hidden).count()
    }

    pub fn active(&self) -> Option<&Category> {
        self.categories.get(self.active_index)
    }

    pub fn has_type(&self, cat_type: CategoryType) -> bool {
        self.categories.iter().any(|c| c.cat_type == cat_type)
    }

    /// 抹掉会话态明文（解锁后的正文与 session_pin）后的副本。
    ///
    /// 用 `lock()` 而不是直接赋 `None`：clone 出来的那份 String 若不清零就被释放，
    /// 明文 PIN 会留在已释放的堆内存里。这条路径每次保存都会走一遍。
    pub fn sanitized_for_disk(&self) -> AppState {
        let mut copy = self.clone();
        for cat in &mut copy.categories {
            cat.lock();
        }
        copy
    }

    /// 发往前端的快照。
    ///
    /// 前端只需要知道「有没有设过 PIN」，不需要拿到密文信封本身。把 salt / nonce /
    /// ciphertext 一起送进 webview 等于白送一份可离线爆破的材料 —— 明文没泄露，
    /// 但攻击者不必再接触磁盘就能拿到爆破所需的一切。
    ///
    /// 两个派生标记都必须读**原始**状态：`sanitized_for_disk()` 已经在副本上
    /// 跑过 `lock()`，副本里的 `unlocked_text` 一律是 None，拿它判解锁态永远得 false。
    pub fn for_ipc(&self) -> AppState {
        let mut copy = self.sanitized_for_disk();
        for (cat, original) in copy.categories.iter_mut().zip(&self.categories) {
            cat.pin_is_set = original.secret.is_some();
            cat.is_unlocked = original.unlocked_text.is_some();
            cat.secret = None;
        }
        copy
    }

    /// 导出备份时「不带私密内容」的那份副本。
    ///
    /// 密文信封本身就是一份可离线爆破的材料：`unlock_secret` 的冷却门只在本机生效，
    /// 备份文件一旦离开这台机器，攻击者可以不受限次地猜 PIN。备份常常落在下载目录、
    /// 网盘、聊天记录里 —— 比应用自己的数据目录松得多的地方。所以「要不要一起导出」
    /// 必须由用户明确选，默认不带。
    pub fn without_secrets(&self) -> AppState {
        let mut copy = self.sanitized_for_disk();
        for cat in &mut copy.categories {
            cat.secret = None;
        }
        copy
    }
}

pub fn new_id(prefix: &str) -> String {
    format!(
        "{}-{}",
        prefix,
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct PaletteDef {
    pub id: &'static str,
    pub name: &'static str,
    pub tab_color: &'static str,
    pub bg: &'static str,
    pub border: &'static str,
    pub text: &'static str,
    pub is_dark: bool,
}

pub const PALETTES: &[PaletteDef] = &[
    PaletteDef {
        id: "pure_white",
        name: "极简白",
        tab_color: "#475569",
        bg: "#ffffff",
        border: "#cbd5e1",
        text: "#0f172a",
        is_dark: false,
    },
    PaletteDef {
        id: "warm_paper",
        name: "素雅纸",
        tab_color: "#b45309",
        bg: "#fafaf9",
        border: "#d6d3d1",
        text: "#1c1917",
        is_dark: false,
    },
    PaletteDef {
        id: "ice_blue",
        name: "冷萃蓝",
        tab_color: "#2563eb",
        bg: "#f8fafc",
        border: "#cbd5e1",
        text: "#0f172a",
        is_dark: false,
    },
    PaletteDef {
        id: "mint_green",
        name: "松石青",
        tab_color: "#059669",
        bg: "#f8fafc",
        border: "#cbd5e1",
        text: "#0f172a",
        is_dark: false,
    },
    PaletteDef {
        id: "lavender",
        name: "灰岩紫",
        tab_color: "#6d28d9",
        bg: "#fafafa",
        border: "#d4d4d8",
        text: "#18181b",
        is_dark: false,
    },
    PaletteDef {
        id: "dark_zen",
        name: "暗夜黑",
        tab_color: "#334155",
        bg: "#18181b",
        border: "#27272a",
        text: "#f4f4f5",
        is_dark: true,
    },
    PaletteDef {
        id: "rose_secret",
        name: "暗绯红",
        tab_color: "#be123c",
        bg: "#fafafa",
        border: "#d4d4d8",
        text: "#18181b",
        is_dark: false,
    },
];

pub const DEFAULT_THEME_INDEX: usize = 4;

pub fn tab_short_name(name: &str) -> String {
    let trimmed = name.trim();
    let chars: Vec<char> = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.is_empty() {
        return "…".to_string();
    }
    chars.iter().take(2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_type_keys_roundtrip_and_match_legacy_strings() {
        for t in CategoryType::ALL {
            assert_eq!(CategoryType::from_key(t.key()), t);
            let json = serde_json::to_string(&t).unwrap();
            assert_eq!(json, format!("\"{}\"", t.key()));
        }
        assert_eq!(CategoryType::from_key("bogus"), CategoryType::Todo);
    }

    #[test]
    fn only_timeline_and_secret_are_unique() {
        assert!(CategoryType::Timeline.is_unique());
        assert!(CategoryType::Secret.is_unique());
        assert!(!CategoryType::Todo.is_unique());
        assert!(!CategoryType::Normal.is_unique());
    }

    #[test]
    fn due_at_serializes_in_prototype_iso_form() {
        let item = TodoItem::new("测试", crate::datetime::parse_flexible("2026-08-21T18:00"));
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("\"due_at\":\"2026-08-21T18:00\""), "{json}");
        let back: TodoItem = serde_json::from_str(&json).unwrap();
        assert_eq!(back.due_at, item.due_at);
    }

    #[test]
    fn unparseable_due_at_degrades_to_someday_instead_of_failing() {
        let json = r#"{"id":"td-1","text":"x","due_at":"today 18:00"}"#;
        let item: TodoItem = serde_json::from_str(json).unwrap();
        assert_eq!(item.due_at, None);
    }

    #[test]
    fn app_state_reads_a_file_missing_every_optional_field() {
        let state: AppState = serde_json::from_str("{}").unwrap();
        assert_eq!(state.schema_version, SCHEMA_VERSION);
        assert!(state.categories.is_empty());
        assert_eq!(state.active_index, 0);
    }

    #[test]
    fn ids_do_not_collide_the_way_the_old_counter_did() {
        let ids: std::collections::HashSet<String> = (0..500).map(|_| new_id("cat")).collect();
        assert_eq!(ids.len(), 500);
        assert!(ids.iter().all(|id| id.starts_with("cat-")));
    }

    #[test]
    fn every_palette_carries_the_body_colors() {
        assert_eq!(PALETTES.len(), 7);
        for p in PALETTES {
            assert!(p.bg.starts_with('#') && p.bg.len() == 7, "{}", p.id);
            assert!(p.border.starts_with('#'), "{}", p.id);
            assert!(p.text.starts_with('#'), "{}", p.id);
        }
        assert_eq!(PALETTES[DEFAULT_THEME_INDEX].id, "lavender");
        assert_eq!(PALETTES.iter().filter(|p| p.is_dark).count(), 1);
    }

    #[test]
    fn tab_short_name_is_generic() {
        assert_eq!(tab_short_name("日程时间轴"), "日程");
        assert_eq!(tab_short_name("工作笔记"), "工作");
        assert_eq!(tab_short_name("随便起的名字"), "随便");
        assert_eq!(tab_short_name(" A B "), "AB");
        assert_eq!(tab_short_name("   "), "…");
    }

    #[test]
    fn locking_clears_plaintext_and_disk_copy_never_has_it() {
        let mut cat = Category::new(CategoryType::Secret, "私密", 6);
        cat.secret = Some(crate::crypto::seal("1379", "机密内容").unwrap());
        cat.unlocked_text = Some("机密内容".to_string());
        cat.session_pin = Some("1379".to_string());
        assert!(cat.unlocked_text.is_some());
        assert_eq!(cat.visible_memo(), "机密内容");

        let mut state = AppState::default();
        state.categories.push(cat);
        let json = serde_json::to_string(&state.sanitized_for_disk()).unwrap();
        assert!(!json.contains("机密内容"));
        assert!(!json.contains("1379"));

        state.categories[0].lock();
        assert!(state.categories[0].unlocked_text.is_none());
        assert_eq!(state.categories[0].visible_memo(), "");
    }

    #[test]
    fn the_sanitized_copy_holds_no_session_state_in_memory() {
        // 撤销栈现在存的就是这份副本。上一个测试只看序列化结果，而
        // unlocked_text / session_pin 本来就是 serde(skip)，JSON 里永远看不到
        // 它们 —— 那条断言无法区分「字段已清空」和「字段只是没被序列化」。
        // 真正需要保证的是内存中的字段确实空了。
        let mut cat = Category::new(CategoryType::Secret, "私密", 6);
        cat.secret = Some(crate::crypto::seal("PIN123456", "机密内容").unwrap());
        cat.unlocked_text = Some("机密内容".to_string());
        cat.session_pin = Some("PIN123456".to_string());

        let mut state = AppState::default();
        state.categories.push(cat);

        let snapshot = state.sanitized_for_disk();
        assert!(snapshot.categories[0].unlocked_text.is_none());
        assert!(snapshot.categories[0].session_pin.is_none());
        assert!(
            snapshot.categories[0].secret.is_some(),
            "密文必须保留，否则撤销会销毁数据"
        );

        // 脱敏取的是副本，不该影响当前会话
        assert!(state.categories[0].unlocked_text.is_some());
    }

    #[test]
    fn the_ipc_snapshot_ships_a_flag_instead_of_the_envelope() {
        // 密文信封（salt + nonce + ciphertext）此前会完整送进 webview。明文没泄露，
        // 但那等于白送一份可离线爆破的材料 —— 攻击者不必再接触磁盘。
        let mut cat = Category::new(CategoryType::Secret, "私密", 6);
        cat.secret = Some(crate::crypto::seal("PIN123456", "机密内容").unwrap());
        cat.unlocked_text = Some("机密内容".to_string());
        cat.session_pin = Some("PIN123456".to_string());

        let mut state = AppState::default();
        state.categories.push(cat);

        let wire = state.for_ipc();
        assert!(
            wire.categories[0].secret.is_none(),
            "信封不该出现在 IPC 载荷里"
        );
        assert!(wire.categories[0].pin_is_set, "但前端仍需知道已设过 PIN");

        let json = serde_json::to_string(&wire).unwrap();
        assert!(!json.contains("PIN123456"));
        assert!(!json.contains("机密内容"));
        assert!(!json.contains("ciphertext"), "序列化结果里不该有密文字段");

        // 落盘副本必须仍然带着信封，否则数据就没了
        let disk = state.sanitized_for_disk();
        assert!(disk.categories[0].secret.is_some());
    }

    #[test]
    fn a_category_without_a_pin_reports_the_flag_as_false() {
        let mut state = AppState::default();
        state
            .categories
            .push(Category::new(CategoryType::Secret, "私密", 6));

        let wire = state.for_ipc();
        assert!(!wire.categories[0].pin_is_set);
    }

    #[test]
    fn the_ipc_snapshot_reports_the_session_unlock_state() {
        // 解锁态的权威在后端。前端此前只能靠 unlocked_text 是否存在来猜，而那个
        // 字段是 serde(skip)，从来不在快照里 —— 于是任何一次状态刷新都会让界面
        // 弹回锁屏，尽管后端会话仍然握着 session_pin。
        let mut cat = Category::new(CategoryType::Secret, "私密", 6);
        cat.secret = Some(crate::crypto::seal("PIN123456", "机密内容").unwrap());

        let mut state = AppState::default();
        state.categories.push(cat);

        // 未解锁
        let wire = state.for_ipc();
        assert!(wire.categories[0].pin_is_set);
        assert!(!wire.categories[0].is_unlocked);

        // 解锁后
        state.categories[0].unlocked_text = Some("机密内容".to_string());
        state.categories[0].session_pin = Some("PIN123456".to_string());
        let wire = state.for_ipc();
        assert!(
            wire.categories[0].is_unlocked,
            "for_ipc 必须读原始状态：副本已被 lock() 清空过"
        );
        // 标记为真，但正文本身仍然不下发
        assert!(wire.categories[0].unlocked_text.is_none());
        let json = serde_json::to_string(&wire).unwrap();
        assert!(!json.contains("机密内容"));

        // 重新上锁后标记要跟着回落
        state.categories[0].lock();
        assert!(!state.for_ipc().categories[0].is_unlocked);
    }

    #[test]
    fn clamp_active_handles_shrunken_lists() {
        let mut state = AppState {
            active_index: 9,
            ..AppState::default()
        };
        state.clamp_active();
        assert_eq!(state.active_index, 0);
        state
            .categories
            .push(Category::new(CategoryType::Todo, "a", 0));
        state
            .categories
            .push(Category::new(CategoryType::Todo, "b", 0));
        state.active_index = 9;
        state.clamp_active();
        assert_eq!(state.active_index, 1);
    }
}
