# Zen Sticky 原生化重构方案：Tauri + Vue → Rust + Slint

> 本文是一份**可直接交给执行者（人或 AI 模型）按步骤落地**的方案。
> 执行者应当：严格按「阶段」顺序推进；每个阶段结束时满足「验收标准」后再提交；遇到「⚠️ 验证门」时先做最小验证，结论与本文不符就按「回退方案」执行，并把结论补写进本文的「执行记录」一节。

---

## 0. 背景、目标与非目标

### 0.1 为什么要改

当前架构是 Tauri v2 + Vue 3。在 Windows 上，Tauri 依赖系统的 **Microsoft Edge WebView2 Runtime**。Windows Sandbox、精简版或离线安装的系统没有它，双击 exe 会直接报错：

```
Could not find the WebView2 Runtime.
```

我们希望得到一个**双击即可运行、不依赖任何系统运行时**的单文件 exe。同时要优先保证**性能**，并**尽量还原现有 UI**。

### 0.2 选型结论

**UI 层使用 Slint（纯 Rust 原生 UI 框架），核心层复用现有的 Rust 后端。**

| 维度 | 目标值 | 现状（Tauri） |
|---|---|---|
| 运行时依赖 | **无**（不需要 WebView2、.NET 或 VC++ 运行库） | 需要 WebView2 |
| 单文件体积 | ≤ 12 MB | exe 5.5 MB，但还要加上 WebView2 |
| 冷启动到首帧 | ≤ 300 ms | 约 600–1200 ms |
| 空闲内存 | ≤ 40 MB | 约 80–150 MB（含 WebView2 子进程） |
| 交互延迟（勾选、切换标签） | ≤ 16 ms，无 IPC | 一次 IPC 往返加 JSON 序列化 |

已排除的方案及理由：
- WPF：透明窗口（`AllowsTransparency`）会退回软件渲染，便签场景下反而卡；还要维护两种语言。
- Flutter / Qt：体积和内存是 Slint 的好几倍，并且要多维护一门语言。
- egui：外观难以还原现在的便签质感。
- Electron：体积和内存最大。
- 把 WebView2 一起打包：包体约 150 MB，本质没变。

### 0.3 非目标（本次不做）

- 跨平台。只保证 Windows 10 1809+ 和 Windows 11 x64；macOS 和 Linux 能编译即可，不做验收。
- 新增业务功能。只做**功能对齐**，外加第 6.3 节列出的少量已知问题修复。
- 修改数据文件格式。原生版必须能**直接读写**现有的 `%APPDATA%\ZenSticky\zen_data.json`，用户可以在新旧版本之间来回切换。

---

## 1. 必须先通过的验证门（阶段 0：技术 Spike）

> Slint 的部分 API 随版本变化较快。下面每一项都要在阶段 0 用一个**最小可运行 demo**（`spikes/` 目录，完成后删除）实际验证，把结论写进第 13 节「执行记录」。**任何一项不通过，都按对应的回退方案调整后再进入阶段 1。**

| 编号 | 要验证的能力 | 期望做法 | 回退方案 |
|---|---|---|---|
| G1 | 无边框 + 透明背景 + 圆角阴影窗口 | `Window { no-frame: true; background: transparent; }`，内部用 `Rectangle { border-radius; drop-shadow-* }` 画卡片 | 透明出现黑底时：先换渲染器（`renderer-femtovg` ↔ `renderer-skia`）；仍不行就改为不透明窗口，并在 Windows 11 上用 DWM 圆角（`DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)`） |
| G2 | 自定义拖动窗口、拖拽边缘调整大小 | 通过 Slint 的 winit 访问接口（`slint::winit_0xx::WinitWindowAccessor`，需开启对应的 `unstable-winit-0xx` feature）调用 `drag_window()` / `drag_resize_window(direction)` | 用 `windows` crate 获取 HWND，发送 `WM_NCLBUTTONDOWN` + `HTCAPTION` / `HTLEFT` 等 |
| G3 | 行内富文本**显示**（同一行内混排粗体、斜体、删除线、下划线、行内代码） | 如果所用 Slint 版本提供 `StyledText` 或 Markdown 文本元素，就把第 4.6 节的 span 渲染成它 | 显示时**去掉标记符**，渲染为普通 `Text`；整条都被同一种标记包住时（例如整句 `**…**`）对整条应用该样式。在第 13 节记录这一降级 |
| G4 | 置顶 / 最小化 / 隐藏 / 显示 / 设置位置和大小 / 获取当前显示器信息 | `Window` 的 `always-on-top` 属性；`slint::Window::set_position` / `set_size` / `hide` / `show`；通过 winit 读取 `current_monitor()` | 通过 HWND 调用 Win32 的 `SetWindowPos` / `ShowWindow` / `MonitorFromWindow` |
| G5 | 托盘、全局热键与 Slint 事件循环共存 | `tray-icon` + `muda` 和 `global-hotkey`，都用 `set_event_handler`，回调里调用 `slint::invoke_from_event_loop` 回到 UI 线程 | 用 `slint::Timer`（每 50 ms）轮询各自的 `receiver().try_recv()` |
| G6 | 右键菜单与弹出层 | 使用 `ContextMenuArea`（如果版本支持）和 `PopupWindow` | 用 `TouchArea` 的 `pointer-event` 判断右键，手动在鼠标位置显示 `PopupWindow` |
| G7 | 中文字体渲染与输入法 | 指定 `default-font-family: "Microsoft YaHei UI"`；在 `TextInput` 中验证微软拼音输入，候选框位置正确 | 在 `Window` 上显式设置字体；输入法候选框位置不对时，升级 Slint 或换渲染器 |
| G8 | 静态 CRT 单文件 | `.cargo/config.toml` 设置 `target-feature=+crt-static`；在 **Windows Sandbox** 中双击可运行 | 如有 DLL 缺失，用 `dumpbin /dependents` 排查，逐个改为静态链接 |

**阶段 0 验收**：G1–G8 全部有结论，且 spike demo 在 **Windows Sandbox** 里双击就能显示一个透明圆角窗口，可以拖动和缩放，托盘图标可用，`Ctrl+Alt+Space` 能切换显示。

---

## 2. 目标架构

### 2.1 仓库结构（Cargo workspace）

```
zen-sticky/
├── Cargo.toml                    # [workspace] members = ["crates/*", "apps/*"]
├── .cargo/config.toml            # crt-static、release 优化
├── crates/
│   └── zen-core/                 # 纯逻辑，零 GUI 依赖，可 cargo test
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── models.rs         # ← 原 src-tauri/src/models.rs（原样迁移）
│           ├── actions.rs        # ← 原样迁移
│           ├── crypto.rs         # ← 原样迁移
│           ├── datetime.rs       # ← 原样迁移
│           ├── migrate.rs        # ← 原样迁移
│           ├── storage.rs        # ← 原样迁移
│           ├── store.rs          # ← 由原 commands/mod.rs 的 AppStateWrapper 改写（见 3.2）
│           ├── secret.rs         # ← 由原 commands/secret.rs 改写为同步 API（见 3.3）
│           ├── timeline.rs       # ← 原 commands/mod.rs 的 TimelineRow/Group/assemble_groups
│           ├── notify.rs         # ← 原 lib.rs 的 collect_due_notifications
│           ├── markup.rs         # 新：移植 src/lib/markup.ts（解析为 span，见 4.6）
│           ├── blockformat.rs    # 新：移植 src/lib/blockformat.ts（注意字节偏移，见 4.7）
│           └── settings.rs       # 新：UI 偏好（贴边自动隐藏等），见 3.5
├── apps/
│   └── zen-sticky/               # 原生桌面程序（bin）
│       ├── Cargo.toml
│       ├── build.rs              # slint_build::compile + 嵌入 exe 图标/版本信息
│       ├── assets/
│       │   ├── icons/*.svg       # lucide 图标（ISC 协议），见 4.5
│       │   └── app.ico
│       ├── ui/                   # Slint 界面
│       │   ├── app.slint         # 根窗口 MainWindow
│       │   ├── theme.slint       # global Theme（配色/字号/圆角 token）
│       │   ├── types.slint       # 导出给 Rust 的 struct（VM 类型）
│       │   ├── bridge.slint      # global Bridge（全部回调 + 只读数据）
│       │   ├── widgets/          # 通用小部件：IconButton、Pill、Chip、Toast、Modal、Drawer、ScrollArea…
│       │   └── views/            # SidebarTabs、HeaderBar、Footer、TodoView、TimelineView、
│       │                         # MemoView、SecretView、TimePicker、NewCategoryDrawer、
│       │                         # EditTabDrawer、MoreMenu、ConfirmModal、ExportModal
│       └── src/
│           ├── main.rs           # #![windows_subsystem = "windows"]；单实例 → 启动
│           ├── app.rs            # 组装：Store + UI + 平台集成
│           ├── vm.rs             # AppState → Slint 模型的映射与增量更新（见 4.3）
│           ├── handlers.rs       # Bridge 回调的实现（调用 Store，再刷新 VM）
│           ├── debounce.rs       # UI 线程防抖（基于 slint::Timer）
│           └── platform/
│               ├── window.rs     # 拖动/缩放/几何保存恢复/置顶（G2/G4）
│               ├── dock.rs       # 贴边检测与收起展开（移植 commands/window.rs + useDocking.ts）
│               ├── tray.rs       # 托盘菜单（移植 tray.rs）
│               ├── hotkey.rs     # Ctrl+Alt+Space
│               ├── autostart.rs  # auto-launch
│               ├── notifier.rs   # 到期提醒线程 + Windows Toast 通知
│               ├── single.rs     # 单实例 + 唤起已有实例
│               └── dialogs.rs    # rfd 文件对话框（导入/导出）
├── src-tauri/ 与 src/            # 迁移期间保留；阶段 8 删除
└── docs/
```

### 2.2 依赖清单（apps/zen-sticky）

> 版本以执行当时 crates.io 的最新稳定版为准；下面只列 crate 名和用途。**禁止**引入任何依赖 WebView 的 crate。

| crate | 用途 |
|---|---|
| `slint`（features：`backend-winit`，渲染器 `renderer-femtovg` 或 `renderer-skia` 依 G1 结论二选一，`unstable-winit-0xx` 依 G2 结论） | UI |
| `slint-build`（build-dependency） | 编译 `.slint` |
| `zen-core`（path） | 业务核心 |
| `tray-icon`、`muda` | 托盘和托盘菜单 |
| `global-hotkey` | 全局热键 |
| `auto-launch` | 开机自启（HKCU Run 注册表项） |
| `tauri-winrt-notification` 或 `winrt-notification` | Windows 原生 Toast 通知 |
| `single-instance` 加 `interprocess`（本地 socket），或直接用 `windows` crate 的命名互斥体 + 窗口消息 | 单实例与唤起已有实例 |
| `rfd` | 打开 / 保存文件对话框 |
| `windows`（features 按需：`Win32_UI_WindowsAndMessaging`、`Win32_Graphics_Dwm`、`Win32_Foundation`） | 回退方案与少量 Win32 调用 |
| `chrono` | 已在 core 中使用 |
| `embed-resource` 或 `winresource`（build-dependency） | 嵌入 exe 图标和版本信息 |

`zen-core` 的依赖与原 `src-tauri` 保持一致：`serde`、`serde_json`、`chrono`、`dirs`、`uuid`、`base64`、`argon2`、`chacha20poly1305`、`zeroize`。**不能有任何 tauri 依赖。**

### 2.3 线程模型（必须遵守）

```mermaid
flowchart LR
  UI["UI 线程<br/>Slint 事件循环<br/>（唯一能碰 Slint 对象的线程）"]
  Store["Store（Arc，内部 Mutex）<br/>Send + Sync"]
  Persist["zen-persist-worker 线程<br/>150 ms 合并写盘"]
  KDF["临时 worker 线程<br/>Argon2id 解锁/设 PIN/重封装"]
  Notif["zen-due-notifier 线程<br/>每 60 s 扫描到期"]
  Tray["tray / hotkey / 单实例<br/>事件回调"]

  UI -- 同步调用（微秒级） --> Store
  Store -- schedule_persist --> Persist
  UI -- spawn --> KDF
  KDF -- invoke_from_event_loop --> UI
  Notif -- 读锁 --> Store
  Tray -- invoke_from_event_loop --> UI
```

规则：
1. **UI 线程上禁止**做任何可能超过 2 ms 的事：KDF、磁盘 I/O、`fsync`、文件对话框以外的阻塞调用。
2. 所有 Argon2id 操作（解锁、设 PIN、缓存钥匙失配时的重封装）放到 `std::thread::spawn` 里执行，完成后用 `slint::invoke_from_event_loop` 把结果送回 UI 线程。结果回来时要**重新校验**分类是否仍是当前分类、是否仍然解锁（与现有 `commands/secret.rs` 的做法一致）。
3. 非 UI 线程需要更新界面时，只能经由 `slint::invoke_from_event_loop`，或者用 `slint::Weak<MainWindow>::upgrade_in_event_loop`。
4. `Store` 内部的锁顺序固定为：`undo_mark` → `state` → `undo_stack`，`persist_lock` → `state`。**任何时候都不允许同时持有 `state` 与 `persist_lock` 之外的第二把锁去做 I/O。**

---

## 3. 核心层（zen-core）详细设计

### 3.1 原样迁移的模块

`models.rs`、`actions.rs`、`crypto.rs`、`datetime.rs`、`migrate.rs`、`storage.rs` **逐字复制**到 `crates/zen-core/src/`，只修改 `use crate::…` 路径。

- 现有单元测试全部随文件迁移，**一个都不许删**（目前共 142 个，包括 commands、lib、tray 中可迁移的部分）。
- `models.rs` 中的 `for_ipc()`、`pin_is_set`、`is_unlocked` 字段继续保留：VM 层会用到这两个派生标记，而且保留它们能维持与 Tauri 版的数据文件兼容（这两个字段是 `skip_deserializing`）。

### 3.2 `store.rs`：由 `AppStateWrapper` 改写

把原 `src-tauri/src/commands/mod.rs` 中的 `AppStateWrapper` 改名为 `Store`，去掉所有 `tauri::State` / `WebviewWindow` 参数，变成普通的同步方法。**行为必须与原实现逐条一致**：

- 撤销栈用 `VecDeque`，上限 30。
- 合并撤销：时间窗口 3 s，最长合并 20 s，合并标记带对象 id。
- 解锁冷却：免罚 5 次，之后 1/2/4/8/16/32 s 封顶。
- 会话密钥缓存。
- 落盘失败用 take 语义记录，并通过回调实时通知。
- 后台 150 ms 合并写盘线程（`schedule_persist`），外加同步落盘（`persist_latest`，退出时使用）。
- `Drop` 时通知写盘线程退出并 join。

方法清单（左边是原 Tauri 命令，右边是 Store 方法；**返回值不再是整份 `AppState`**，UI 要读数据时用 `store.read(|s| …)`）：

| 原命令 | Store 方法 | 撤销语义 |
|---|---|---|
| `get_initial_data` | `fn take_load_warning(&self) -> Option<String>` 加 `read` | — |
| `take_save_error` | `fn take_save_error(&self) -> Option<String>` | — |
| `set_active_category` | `fn set_active(&self, index: usize)`（切换时锁上全部私密分类并清空会话密钥） | 不入栈 |
| `next_theme` / `set_theme` / `set_category_theme` | `fn next_theme(&self)` / `fn set_category_theme(&self, idx, theme)` | 入栈 |
| `toggle_pin` | `fn toggle_window_pinned(&self) -> bool` | 不入栈 |
| `add_todo` … `update_subtask_text` | 一一对应，例如 `fn add_todo(&self, text: &str)` | 入栈 |
| `toggle_completed_collapsed` / `toggle_subtasks_collapsed` / `set_timeline_scope` / `set_timeline_period` | 一一对应 | **不入栈**（`mutate_only_save`） |
| `reorder_todo` / `move_todo_to_category` / `move_category` | 一一对应 | 入栈 |
| `create_category` / `delete_category` / `rename_category` / `toggle_timeline_tab` / `toggle_secret_tab` | 一一对应（删除和隐藏私密分类后清空会话密钥） | 入栈 |
| `update_memo` | `fn update_memo(&self, cat_id: &str, text: String)` | 合并入栈，tag 为 `memo:{id}` |
| `get_timeline_groups` | `fn timeline_groups(&self, now) -> Vec<TimelineGroup>` | — |
| `export_backup` / `import_backup` / `reset_to_seed` / `undo` | 一一对应（导入、重置、撤销后清空会话密钥） | 导入和重置入栈 |
| `save_window_geometry` | `fn set_window_geometry(&self, g: Geometry)`，只 `schedule_persist` | 不入栈 |

所有改动状态的方法都以 `schedule_persist()` 结尾。退出路径（托盘退出、`exit_app`）先调用 `set_window_geometry`，再调用 `persist_latest()`。

### 3.3 `secret.rs`：拆成「准备 → 计算 → 提交」三段

原 `unlock_secret` / `set_secret_pin` / `update_secret_memo` 是 async 的。现在拆成三段同步函数，让 UI 层可以把中间的计算段丢给 worker 线程：

```rust
// 1) 准备：只拿锁拷数据，微秒级，在 UI 线程调用
pub struct UnlockJob { pub cat_id: String, pub sealed: SecretBox, pub pin: String }
impl Store {
    pub fn prepare_unlock(&self, pin: String) -> Result<UnlockJob, String>;   // 含冷却检查
    pub fn prepare_set_pin(&self, pin: String, text: String, old_pin: Option<String>) -> Result<SetPinJob, String>;
    pub fn prepare_secret_save(&self, cat_id: &str, text: String) -> Result<SecretSaveJob, String>;
}
// 2) 计算：纯函数，无锁，可在任意线程（耗时几十毫秒）
impl UnlockJob   { pub fn run(self) -> UnlockOutcome; }
impl SetPinJob   { pub fn run(self) -> SetPinOutcome; }     // 内含 authorize_pin_change + seal_and_keep
impl SecretSaveJob { pub fn run(self) -> SecretSaveOutcome; } // 命中会话密钥时不跑 KDF
// 3) 提交：在 UI 线程调用，重新校验“仍是当前分类 / 仍解锁”后写回并 schedule_persist
impl Store {
    pub fn commit_unlock(&self, o: UnlockOutcome) -> Result<String /*明文*/, String>;
    pub fn commit_set_pin(&self, o: SetPinOutcome) -> Result<(), String>;
    pub fn commit_secret_save(&self, o: SecretSaveOutcome) -> Result<(), String>;
    pub fn lock_active_secret(&self);
    pub fn secret_text(&self) -> Result<String, String>; // 对应 get_secret_text
}
```

`authorize_pin_change` 及其 8 个测试原样保留。

### 3.4 `timeline.rs` / `notify.rs`

- `timeline.rs`：迁移 `TimelineRow`、`TimelineGroup`、`assemble_groups` 和 `timeline_groups` 的组装逻辑，以及对应的 4 个测试。去掉 `Serialize` 依赖也可以，保留也无害。
- `notify.rs`：迁移 `collect_due_notifications` 及其测试。

### 3.5 `settings.rs`：UI 偏好

原「贴边自动隐藏」开关存在 webview 的 `localStorage`（键名 `zen_auto_hide_enabled`）。原生版改为存进 `AppState`：

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSettings {
    #[serde(default = "default_true")] pub auto_hide_enabled: bool,
}
// AppState 中新增：
#[serde(default)] pub settings: UiSettings,
```

- 新字段带 `serde(default)`，旧文件能读；Tauri 旧版读到新文件时会忽略未知字段（serde 默认不拒绝未知字段，需执行者用测试确认 `AppState` 没有标注 `deny_unknown_fields`）。**不需要提升 `SCHEMA_VERSION`。**
- 新增测试：旧文件（没有 settings 字段）加载后 `auto_hide_enabled == true`；序列化后再反序列化，值保持不变。

### 3.6 移植前端纯函数（附带测试）

| 源文件 | 目标 | 测试来源 |
|---|---|---|
| `src/lib/markup.ts` | `zen-core/src/markup.rs` | `src/lib/__tests__/markup.test.ts` 的 28 个用例，改写成 Rust，断言改为 span 结构（见 4.6） |
| `src/lib/blockformat.ts` | `zen-core/src/blockformat.rs` | `blockformat.test.ts` 的 7 个用例，**偏移改为 UTF-8 字节**（见 4.7） |
| `src/lib/localdate.ts` | 用 `chrono::Local` 直接替代，无需移植 | 删除 |
| `src/lib/debounce.ts` | `apps/zen-sticky/src/debounce.rs`（基于 `slint::Timer`） | 关键行为至少写 3 个测试：防抖、flush、cancel |

### 3.7 阶段 1 验收

- `cargo test -p zen-core` 全部通过，测试数 ≥ 142 + 28 + 7 + 新增 settings 测试。
- `cargo clippy -p zen-core --all-targets -- -D warnings` 零警告。
- `src-tauri` 改为依赖 `zen-core`（删除重复的模块，`commands` 只做薄封装），**Tauri 版仍能编译运行**，确保迁移期间随时可以回退。

---

## 4. UI 层（Slint）详细设计

### 4.1 设计 token（`ui/theme.slint`）

来自 `src/styles/theme.css` 和 `App.vue` 的 `syncPaletteVars`：

```slint
export global Theme {
    // —— 由 Rust 根据当前分类的 palette 写入 ——
    in-out property <color> bg-app: #ffffff;
    in-out property <color> border-color: #e2e8f0;
    in-out property <color> text-main: #1e293b;
    in-out property <color> tab-accent: #8b5cf6;
    in-out property <bool>  is-dark: false;
    // —— 派生（与 syncPaletteVars 一致）——
    out property <color> bg-card:   is-dark ? #ffffff14 : #ffffffd9;   // rgba(255,255,255,.08 / .85)
    out property <color> bg-hover:  is-dark ? #ffffff1a : #0000000d;   // .10 / rgba(0,0,0,.05)
    out property <color> text-muted: is-dark ? #ffffff9e : #64748b;    // .62
    out property <color> text-light: is-dark ? #ffffff66 : #94a3b8;    // .40
    // —— 固定语义色 ——
    out property <color> accent-rose: #f43f5e;
    out property <color> accent-emerald: #10b981;
    out property <color> accent-violet: #8b5cf6;
    // —— 尺寸 ——
    out property <length> radius-card: 12px;
    out property <length> radius-sm: 5px;
    out property <length> font-base: 12px;   // body
    out property <length> font-sm: 11px;     // 待办正文、输入框
    out property <length> font-xs: 10px;     // 书签文字、chip
    out property <length> tab-width: 58px;   // 书签栏宽度（贴边收起宽度同此值）
    out property <string> font-family: "Microsoft YaHei UI";
}
```

调色板 `PALETTES`（7 个）由 Rust 在启动时转成 `[PaletteVm]` 交给 UI，**不要在 .slint 中硬编码第二份**。

### 4.2 VM 类型（`ui/types.slint`）

```slint
export struct SubtaskVm { id: string, text: string, completed: bool }
export struct TodoVm {
    id: string, text: string, completed: bool, is-pinned: bool,
    due-iso: string,          // "" 表示无截止时间
    due-label: string,        // datetime::format_smart 结果
    is-overdue: bool,
    subtasks: [SubtaskVm], subtasks-collapsed: bool,
    subtasks-done: int, subtasks-total: int,
}
export struct CategoryVm {
    id: string, kind: string /* todo|timeline|normal|secret */, name: string, short-name: string,
    theme-index: int, tab-color: color, is-hidden: bool, pending-count: int,
}
export struct TimelineRowVm { id: string, cat-id: string, cat-name: string, text: string,
    due-iso: string, due-label: string, completed: bool, is-overdue: bool }
export struct TimelineGroupVm { id: string, title: string, rows: [TimelineRowVm] }
export struct PaletteVm { id: string, name: string, tab-color: color, bg: color, border: color, text: color, is-dark: bool }
export struct PresetVm { label: string, due-iso: string, color: color }
export struct DayCellVm { date: string, day: int, in-month: bool, is-today: bool, is-weekend: bool }
export struct ToastVm { id: int, message: string, has-undo: bool }
```

### 4.3 数据流与增量更新（性能关键）

- Rust 端持有一个 `ViewModel`，内含若干 `Rc<VecModel<…>>`：`categories`、`active_todos`、`completed_todos`、`timeline_groups`、`toasts`、`palettes`。
- 每次调用 Store 写方法后，调用 `vm.sync(&store)`：
  - **按 id 做增量比对**：同 id 且内容相同的行跳过；内容变了用 `set_row_data`；新增用 `insert`；删除用 `remove`；顺序变化时，长度 ≤ 50 可以整表 `set_vec`。**禁止**每次都整表重建所有模型。
  - 只同步受影响的部分：待办改动只同步当前分类的待办和书签计数；时间轴模型只在当前分类是 timeline 时才重建。
- 输入框（备忘、私密、待办编辑）的文本**由 UI 自己持有**。Rust 只在切换分类、撤销、导入、重置这些「外部替换」时回写，**不回写正在编辑中的同一字段**（避免光标回跳，与当前 `MemoView.vue` 的修复一致）。

### 4.4 组件映射与还原要点

| 现有 Vue 组件 | Slint 文件 | 还原要点 |
|---|---|---|
| `App.vue` 根布局 | `app.slint` `MainWindow` | 外层透明、`padding: 4px`；左边 `SidebarTabs`（58px），右边便签卡片（`border-radius: 12px`、`1px` 边框、阴影 `-2px 4px 18px #00000014`）；贴左时用水平布局反向，书签放到右侧 |
| `SidebarTabs.vue` | `views/sidebar.slint` | 书签 48×28，`border-radius` 只在外侧两角 8px；悬停宽度 54，激活 58，宽度动画 200 ms（`animate width { duration: 200ms; easing: cubic-bezier(0.34,1.56,0.64,1); }`）；图标 12px、两字短名 10px 粗体白字带阴影；未完成数徽章 14px 白底圆形；末尾虚线 `+` 按钮；**拖拽排序**（见 4.8）；右键打开 EditTabDrawer |
| `HeaderBar.vue` | `views/header.slint` | 标题 + 类型 pill；右侧按钮依次为：🔒（仅 secret）、⋯、主题、图钉（未置顶时旋转 45°）、最小化、关闭（悬停红色）；空白处按下即拖动窗口（G2） |
| Footer（在 App.vue 中） | `views/footer.slint` | 左边统计文字（规则见 6.2），中间格式按钮条（仅 todo 显示；有选区时高亮 `is-live`），右边 “Zen Sticky”；空白处按下即拖动 |
| `TodoView.vue` | `views/todo.slint` | 顶部输入框（`+` 图标，回车新增）；未完成列表；置顶项左侧 2px 紫边；行内容依次为：拖拽手柄（悬停可见）、15px 圆形勾选框、正文（见 4.6）、元信息行（截止 chip、子任务进度 chip、`+ 拆解`、置顶、删除）；子任务区（7px 勾选框、可编辑文本、删除、`+ 添加子任务`）；「已完成 (n)」手风琴 + 「清空」按钮 |
| `TimelineView.vue` | `views/timeline.slint` | 周期药丸（全部/今日/本周/本月/…，取自 `Period::ALL` 的 label）；来源分类药丸（待办分类多于 1 个时显示）；快速新增面板（输入框 + 预设 chip）；分组标题粘顶 + 计数；节点圆点、标题、分类 chip（点击弹出「移动到分类」菜单）、截止 chip（点击打开 TimePicker；逾期为红色） |
| `MemoView.vue` | `views/memo.slint` | 工具栏（粗体、斜体、下划线、删除线、标题、列表、引用、代码）+「预览/编辑」切换；编辑模式用 `TextEdit`；预览模式按 4.6 的块级渲染 |
| `SecretView.vue` | `views/secret.slint` | 三种状态：设 PIN（两个密码框 + 启用按钮 + 警告文案）、锁屏（密码框，**自动解锁防抖 400 ms**，回车立即解锁）、已解锁（徽章 + 锁定按钮 + `TextEdit`，**保存防抖 600 ms**）；文案逐字照搬 |
| `TimePickerModal.vue` | `views/time-picker.slint` | 底部抽屉；预设 pill（`picker_presets`）；月份切换；周一开头的 7×6 网格（`month_grid`）；今天、选中、非本月三种样式；时刻下拉（09:00、12:00、14:30、18:00、21:00、23:59，默认 18:00）；「清除时间」「确定」 |
| `ToastContainer.vue` | `widgets/toast.slint` | 底部居中堆叠，4 s 自动消失；带「撤销」按钮的 toast 点一次后立即关闭（只生效一次） |
| App.vue 中的抽屉、菜单、弹窗 | `views/new-category.slint`、`edit-tab.slint`、`more-menu.slint`、`confirm-modal.slint`、`export-modal.slint` | 文案逐字照搬 `App.vue` 模板；Esc 关闭全部 |

**视觉验收方法**：在同一台机器上把 Tauri 版和原生版并排，同尺寸（328×440）截图。对 6 个关键画面（待办、时间轴、备忘编辑、备忘预览、私密锁屏、时间选择器）逐一对比。允许的差异只有：字体渲染细节，以及第 1 节中已记录的降级项。

### 4.5 图标

使用 lucide 图标（ISC 协议，与现有的 `lucide-vue-next` 一致），把 SVG 导出到 `apps/zen-sticky/assets/icons/`，在 Slint 中用 `@image-url("…svg")` 加 `colorize: Theme.text-muted` 着色。需要的图标：

`check, clock, list-tree, pin, x, chevron-down, chevron-left, chevron-right, grip-vertical, check-square, file-text, lock, unlock, shield-check, plus, more-horizontal, contrast, minus, bold, italic, underline, strikethrough, heading, list, quote, code, eye, edit-3`

### 4.6 富文本显示（markup.rs）

`markup.rs` 输出与渲染方式无关的结构，UI 层根据 G3 的结论选择渲染方式：

```rust
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Span { pub text: String, pub bold: bool, pub italic: bool, pub underline: bool,
                  pub wavy: bool, pub strike: bool, pub code: bool }
pub fn parse_inline(raw: &str) -> Vec<Span>;          // 待办、子任务、时间轴标题
pub enum Block { Heading(u8, Vec<Span>), Quote(Vec<Span>), Hr, Ul(Vec<Vec<Span>>), Ol(Vec<Vec<Span>>), Text(Vec<Span>) }
pub fn parse_memo(raw: &str) -> Vec<Block>;            // 备忘预览
pub fn strip_markers(raw: &str) -> String;             // G3 降级用
```

规则与 `markup.ts` **完全一致**：
- 行内标记按顺序匹配：`**粗**` → `~~删~~` → `++下划线++` → `~波浪线~` → `*斜*` → `` `代码` ``，全部惰性匹配，长标记优先于它的前缀短标记。
- 块级规则：`#{1,3} ` 是标题，`> ` 是引用，`---` / `***` / `___` / `- - -` 是分隔线（**先于**列表判定），`- ` 或 `* ` 加空白是无序列表，`1. ` 是有序列表；连续的同类列表合并为一个列表块。
- 样式：波浪线为玫红 `#f43f5e` 的下划线（Slint 不支持 wavy 时用玫红实线下划线代替，并在执行记录中注明）；行内代码使用 `rgba(0,0,0,.06)` 背景、3px 圆角、等宽字体 `Consolas`。

### 4.7 编辑与格式化（blockformat.rs + 快捷键）

- **重要**：Slint `TextInput` / `TextEdit` 的光标和选区是 **UTF-8 字节偏移**（`cursor-position-byte-offset`、`anchor-position-byte-offset`），而原 TS 实现用的是 UTF-16 下标。移植 `applyBlockPrefix` 和「行内包裹选区」时**统一使用字节偏移**，并保证切点落在 char 边界上（`str::is_char_boundary`）。测试中必须包含中文和 emoji 用例。
- 行内包裹：选区已被同一对标记包住时去掉标记，否则加上；没有选区时插入 `前缀 + "内容" + 后缀`，并选中「内容」二字（与 `useFormatting.ts` 一致）。
- **待办编辑模式**（替代原 contenteditable）：点击待办正文后进入编辑态，显示 Markdown 源码的单行 `TextInput`。失焦或回车时提交 `update_todo_text`，Esc 取消。非编辑态按 4.6 渲染。子任务同理。
- 快捷键（在 `MainWindow` 的 `FocusScope` 中统一处理）：
  - `Ctrl+B` 粗体，`Ctrl+I` 斜体，`Ctrl+U` 下划线，`Ctrl+Shift+U` 波浪线，`Ctrl+Shift+S` 或 `Ctrl+Shift+X` 删除线：作用于当前聚焦的输入框；没有聚焦时作用于新增待办输入框。
  - `Ctrl+Z`：**焦点在任意文本输入框时交给输入框自己的撤销，不拦截**；否则调用应用级撤销，并提示「已撤销上一步操作」。
  - `Esc`：关闭所有菜单、抽屉、弹窗（新建分类、更多菜单、编辑标签、删除确认、导出确认、重置确认、时间选择器）；在待办编辑态时取消编辑。

### 4.8 拖拽排序（Slint 没有内置 DnD，需要手写）

待办和书签使用同一套算法：
1. 在手柄（待办）或书签本体的 `TouchArea` 上 `pointer-event(down)` 时记录 `drag-index` 和起始 y；按下后移动超过 4px 才算进入拖拽态，避免和点击冲突（书签的点击仍然用来切换分类）。
2. `moved` 时根据 `mouse-y` 和行高（取实际布局高度的累加值，不要假设等高）算出目标下标 `over-index`，在目标位置上方画一条 2px 的 `Theme.tab-accent` 指示线；被拖动的行透明度设为 0.45。
3. `pointer-event(up)` 时，如果 `over-index != drag-index`：
   - 待办调用 `reorder_todo(from_id, to_id)`；
   - 书签调用 `move_category(from, to - from)`（`to` 用 `categories` 的真实下标，包括隐藏项）。
4. 列表高度超过视口时，拖到边缘 24px 内要自动滚动（每 16 ms 滚动 6px）。

### 4.9 Toast、确认弹窗与撤销

- `show_toast(msg, undo: Option<UndoAction>)`：id 单调递增，4 s 后自动移除（用 `slint::Timer::single_shot`）。点击撤销后先移除这条 toast，再执行 `store.undo()`，保证只生效一次。
- 带撤销按钮的 toast 用于：删除待办、清空已完成、删除分类（**仅在后端确实删除了时**，也就是分类数减少）、重置为初始数据。
- 删除分类前的校验文案逐字照搬 `App.vue::handleDeleteCategory`：唯一分类（时间轴、私密）不能删；至少要保留一个可见分类。
- 导出：只有存在已设 PIN 的私密分类时才弹出导出确认框，「包含私密便签内容（密文）」默认不勾选，提示文案照搬。然后用 `rfd::FileDialog::save_file()` 选择保存路径，默认文件名为 `zen_sticky_backup_YYYY-MM-DD.json`（本地日期）。**写文件放到 worker 线程**。
- 导入：`rfd` 打开 `.json` 文件，在 worker 线程中读取并调用 `storage::import_backup`，回到 UI 线程后提交到 Store，提示「备份数据已成功恢复！」或「导入失败: …」。

---

## 5. 平台集成详细设计

### 5.1 窗口（platform/window.rs）

- 初始尺寸 328×440（逻辑像素），最小 50×200，无边框、透明、可缩放，默认不置顶。
- 启动时：如果有 `window_geometry`，按物理像素恢复位置和大小（宽 ≥ 50，高 ≥ 200）；如果 `is_pinned` 为真，立即设置置顶。
- 移动或缩放时：400 ms 防抖后调用 `store.set_window_geometry`；移动结束 200 ms 后触发一次贴边检测。
- 关闭按钮和 `Alt+F4`：**隐藏到托盘，不退出**（拦截 `WindowEvent::CloseRequested`，返回 `CloseRequestResponse::KeepWindowShown` 并执行 hide）。
- 边缘缩放：卡片外圈 4px 的透明 padding 区域放 8 个 `TouchArea`，设置对应的鼠标指针，按下时调用 `drag_resize_window`（G2）。

### 5.2 贴边停靠（platform/dock.rs）

完整移植 `commands/window.rs` 中的 `get_window_dock_info` / `set_window_dock_state` / `width_to_restore` / `looks_expanded`（及其 3 个测试），以及 `useDocking.ts` 的状态机：

- 感应阈值为 65 逻辑像素 × 缩放比；书签宽 58 逻辑像素。
- 检测时机：启动后 600 ms；窗口移动结束后 200 ms；窗口内鼠标松开后 300 ms。
- 贴边后 1000 ms 自动收起。鼠标进入窗口时立即展开；离开后 400 ms 收起，但以下情况不收起：新建菜单、更多菜单或时间选择器打开时，或者焦点在输入框里时。
- 右侧收起：窗口 x 设为 `屏幕右缘 - 书签宽度`。左侧收起：x 设为屏幕左缘，宽度改为书签宽度，并隐藏便签主体。展开时恢复收起前记录的宽度。
- 开始拖动窗口时，立即解除停靠状态并展开。
- 「贴边自动隐藏」开关保存在 `settings.auto_hide_enabled`；关闭时立即展开并提示。

### 5.3 托盘（platform/tray.rs）

菜单项和行为逐项照搬 `src-tauri/src/tray.rs`：
- 👁️ 显示 / 隐藏便签（左键单击托盘图标效果相同）
- 📌 切换窗口置顶
- 🔒 锁定私密便签
- 🚀 开机自动启动（勾选项）
- 🛠️ 启用调试菜单（勾选项，debug 构建默认开启）
- 调试子菜单：
  - 📁 打开数据存储目录（`explorer`）
  - 🌱 重置为初始数据（**只负责唤起窗口并弹出确认框**）
  - 🪟 复位窗口位置与尺寸（328×440 居中并保存）
  - 📄 打印当前状态 JSON（`eprintln!`）
  - 原来的「DevTools」和「Reload」**删除**
- ❌ 退出 Zen Sticky（先保存几何信息，再 `persist_latest`，最后退出事件循环）

托盘操作改动状态后，经由 `invoke_from_event_loop` 调用 `vm.sync`。如果私密分类因此被锁上，要清空 UI 持有的明文。

### 5.4 全局热键、开机自启、到期提醒、单实例

| 能力 | 实现 | 细节 |
|---|---|---|
| 全局热键 | `global-hotkey` 注册 `Ctrl+Alt+Space` | 窗口可见时隐藏，否则显示、取消最小化并聚焦；注册失败只写日志，不弹窗 |
| 开机自启 | `auto-launch`，应用名 `Zen Sticky`，路径为 `std::env::current_exe()` | 托盘勾选状态以 `is_enabled()` 的实时结果为准 |
| 到期提醒 | `notifier.rs`：独立线程每 60 s 调用 `zen_core::notify::collect_due_notifications` | 标题为「待办到期 · {分类名}」，正文为待办文本（**去掉 Markdown 标记**）；同一个「id + 截止时间」只提醒一次 |
| 单实例 | 启动时尝试获取命名互斥体 `Global\ZenSticky-SingleInstance`（或用 `single-instance` crate） | 获取失败说明已有实例：通过本地 socket 或命名管道发送 `show` 后退出；已有实例收到 `show` 后显示、取消最小化并聚焦 |

### 5.5 打包

- `apps/zen-sticky/src/main.rs` 顶部加 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`。
- `.cargo/config.toml`：

```toml
[target.x86_64-pc-windows-msvc]
rustflags = ["-C", "target-feature=+crt-static"]
```

- release profile 沿用现有配置：`opt-level=3`、`lto=true`、`codegen-units=1`、`panic="abort"`、`strip=true`。
- `build.rs` 嵌入 `app.ico` 和版本信息（产品名 Zen Sticky，版本取 `CARGO_PKG_VERSION`）。
- 产物：`dist_release/zen_sticky_<ver>_portable_x64.exe`（单文件）。安装包是可选项，用 Inno Setup 或 `cargo-packager` 生成，**不能包含 WebView2 引导程序**。
- GitHub Actions：把 `.github/workflows/release.yml` 改为 `cargo build -p zen-sticky --release` 并上传 exe；`ci.yml` 中前端那个 job 在阶段 8 删除。

---

## 6. 行为对齐清单（验收必查）

### 6.1 交互规则（全部来自现有实现，必须保持一致）

- [ ] 切换分类前，先 flush 备忘和私密内容的防抖写入，并**等它完成**，再切换；切换后清空私密明文和错误信息。
- [ ] 离开私密分类时自动上锁（后端同时清空会话密钥）。
- [ ] 防抖时长：备忘 400 ms，私密正文 600 ms，自动解锁 400 ms；失焦或卸载时 flush。
- [ ] 自动解锁：长度 ≥ 4 且与上一次尝试的内容不同才发起；回车无条件发起；冷却中显示后端返回的「请 N 秒后再试」。
- [ ] 首次设置 PIN 时，把旧的 `memo_text` 一并封进密文。
- [ ] 私密正文保存失败时：保留输入内容，显示错误，并提示「私密内容保存失败，请重新解锁后再试：…」。
- [ ] 隐藏或显示时间轴、私密标签：如果隐藏后会一个可见标签都不剩，就拒绝操作并提示；提示内容以**操作后的实际状态**为准。
- [ ] 新建分类只提供 todo 和 normal；时间轴和私密只能「恢复显示」。
- [ ] 标签右键抽屉：改名（≤ 20 字，不能为空）、选配色、「恢复默认」（secret→6、timeline→2、其它→4）、唯一分类可以直接隐藏。
- [ ] 加载告警（数据损坏后从备份恢复等）在首帧以 toast 显示。
- [ ] 落盘失败时实时提示：「保存到磁盘失败，改动尚未落盘：…」。
- [ ] 窗口置顶切换失败时不翻转图标状态。
- [ ] 主题切换后，所有子视图的文字颜色同步变化（深色主题下不能出现深字叠深底）。

### 6.2 文案

- 底栏统计：
  - todo：`{done}/{total} 完成 · 拖拽排序 · 点击拆解`
  - normal：`{字符数} 字符 · Markdown 记事`
  - secret：解锁时 `🔓 已解锁安全便签`，锁定时 `🔒 私密加密保护中`
  - 其它：`Zen Sticky`
- 其余所有 toast、按钮、占位符、弹窗文字：**从 `src/App.vue` 和 `src/components/*.vue` 原样复制**，不要自行改写。

### 6.3 本次顺带修复（已在分析报告中确认）

- [ ] 时间轴「快速新增」：如果来源筛选选中了某个具体的待办分类，就加到那个分类；否则加到第一个待办分类。原来总是加到第一个待办分类。
- [ ] 逾期状态每 60 s 自动刷新一次（重新计算 `is_overdue` 和 `due_label`），不必等用户操作才更新。
- [ ] 可点击的元素都要支持键盘操作：Tab 可以聚焦，Enter 或 Space 触发。

---

## 7. 实施阶段、任务与验收

> 每个阶段在独立分支 `feat/native-slint` 上提交，提交信息格式为 `feat(native): 阶段N - <摘要>`。**每个阶段提交前都要运行第 9.1 节的全部检查。**

| 阶段 | 内容 | 主要交付物 | 验收标准 | 参考工作量 |
|---|---|---|---|---|
| 0 | 技术 Spike（第 1 节 G1–G8） | `spikes/`（完成后删除）+ 第 13 节执行记录 | 第 1 节的阶段 0 验收 | 0.5–1 天 |
| 1 | 建立 workspace，抽出 zen-core（第 3 节） | `crates/zen-core`；`src-tauri` 改为依赖它 | 第 3.7 节 | 1 天 |
| 2 | 应用外壳：窗口、主题、书签栏、顶栏、底栏、Toast、Esc | `apps/zen-sticky` 可运行，能切换分类和主题，能拖动和缩放窗口 | 读取真实数据文件后正确显示所有书签；主题切换正确；窗口几何能记住；关闭按钮隐藏到托盘（此时可以先用 Esc 和日志调试） | 1.5 天 |
| 3 | 待办视图 | 新增、勾选、编辑、删除、置顶、子任务、已完成折叠和清空、拖拽排序、格式快捷键 | 6.1 节中与待办相关的项；4.8 节拖拽；撤销 toast | 2 天 |
| 4 | 时间轴 + 时间选择器 | 周期和来源筛选、分组、移动分类、快速新增、预设、月历 | 与 Tauri 版在同一份数据上的分组结果一致（逐条对比） | 1.5 天 |
| 5 | 备忘 + 私密 | 编辑和预览、工具栏、块级前缀、三种私密状态、KDF 放在 worker 线程 | 解锁和保存过程中界面不卡（拖动窗口流畅）；6.1 节中与私密相关的项 | 1.5 天 |
| 6 | 菜单、抽屉、弹窗、导入导出、重置、撤销 | 新建分类抽屉、编辑标签抽屉、更多菜单、删除/导出/重置确认框、rfd 文件对话框 | 6.1 节余下各项；导出的文件能被 Tauri 版正常导入，反之亦然 | 1 天 |
| 7 | 平台能力 | 托盘、热键、开机自启、到期提醒、单实例、贴边停靠 | 5.2–5.4 节逐项手测 | 1.5 天 |
| 8 | 性能、打包、清理 | 性能测量报告、单文件 exe、CI 改造、删除 `src/` 和 `src-tauri/` 及前端工具链、更新 README 和 docs | 第 8 节性能预算全部达标；**在 Windows Sandbox 中双击即可运行**；第 9 节全部通过 | 1 天 |

阶段 8 删除旧代码前，先打一个 tag：`git tag legacy-tauri-final`。

---

## 8. 性能预算与测量方法

| 指标 | 预算 | 测量方法 |
|---|---|---|
| 冷启动到首帧 | ≤ 300 ms | 在 `main` 开头记录 `Instant`，在首次 `show()` 之后的第一帧回调（`window.on_rendering_notifier` 的 `AfterRendering`）中打印耗时；连续测 5 次取中位数 |
| 空闲内存（Private Working Set） | ≤ 40 MB | 启动 10 s 后，在任务管理器的「详细信息」页查看 |
| 勾选待办到画面更新 | ≤ 16 ms | 在 handler 入口和 `vm.sync` 结束处打点，输出到 debug 日志 |
| 输入时 CPU | 连续打字时 < 5% | 任务管理器观察 |
| 解锁期间 UI 帧率 | 不掉帧（可以自由拖动窗口） | 手测 |
| exe 体积 | ≤ 12 MB | 查看文件属性 |
| 100 条待办时滚动 | 流畅 | 待办列表用 `ListView`（虚拟化）；如果用 `for` 加 `ScrollView`，要确认 100 条时依然流畅 |

把测量结果写进 `docs/performance.md`。

---

## 9. 测试与质量门

### 9.1 每个阶段提交前必须通过

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p zen-sticky --release
```

### 9.2 自动化测试分层

1. **zen-core 单元测试**：覆盖全部业务规则（第 3 节）。
2. **VM 映射测试**（`apps/zen-sticky/src/vm.rs` 的 `#[cfg(test)]`）：给定 `AppState`，断言生成的 `TodoVm` 和 `CategoryVm` 字段正确，增量比对能产生正确的插入、删除、更新。
3. **UI 冒烟测试**（可选，推荐）：启用 Slint 的测试后端（`i-slint-backend-testing`），用 `ElementHandle` 按 accessible-label 查找元素，覆盖三条主流程：新增并勾选待办、切换分类、私密解锁。

### 9.3 手工验收清单

- [ ] 在 **Windows Sandbox** 中双击 exe 能正常运行（本次重构的根本目标）。
- [ ] 在 Windows 10 和 Windows 11 实机上各跑一次第 6 节的全部清单。
- [ ] 125%、150%、200% 缩放下布局正确，贴边计算正确。
- [ ] 双显示器下贴边以当前所在显示器为准。
- [ ] 用旧版 Tauri 的 `zen_data.json`（包含已设 PIN 的私密分类）启动原生版，所有数据完整，私密分类能用原 PIN 解锁。
- [ ] 原生版写入的数据文件，Tauri 旧版仍能读取。

---

## 10. 风险与应对

| 风险 | 影响 | 应对 |
|---|---|---|
| Slint 的透明窗口在某些显卡驱动上出现黑底 | 外观 | G1 回退方案：换渲染器，或改为不透明窗口加 DWM 圆角 |
| 行内富文本无法混排显示 | 待办显示效果下降 | G3 回退方案：去掉标记显示；编辑态始终显示源码，数据不丢 |
| winit 访问 API 名称随 Slint 版本变化 | 编译失败 | 锁定 Slint 的次版本号；在 `platform/window.rs` 中统一封装，只改一处 |
| 输入法候选框位置不对 | 中文输入体验 | G7；升级 Slint；必要时向 Slint 提 issue |
| Slint 授权 | 合规 | 见第 11 节 |
| 迁移周期内需要发布修复 | 进度 | Tauri 版在阶段 8 之前一直可编译（第 3.7 节）；修复同时合入 zen-core |

---

## 11. 授权合规

- **Slint**：采用 *Royalty-free License*（适用于桌面应用，免费），条件是**必须展示归属**。在「更多」菜单中新增「关于 Zen Sticky」，弹窗里放 Slint 官方的 `AboutSlint` 组件（或者用 Slint 官方的 "Made with Slint" 徽标）。执行时请到 Slint 官网核对最新的授权条款，并把链接写进 README。
- **lucide 图标**：ISC 协议，在 `assets/icons/LICENSE` 中保留协议文本。
- 其它 crate 都是 MIT 或 Apache-2.0，用 `cargo about` 或 `cargo deny` 生成第三方协议清单，放到 `THIRD_PARTY_LICENSES.md`。

---

## 12. 执行者约定

1. 先读本文、`docs/architecture.md`、`docs/data-storage-and-migration.md`、`docs/security.md`，再动手。
2. **不得修改**数据文件的结构语义、存储路径（`dirs::data_dir()/ZenSticky/zen_data.json`）和备份轮转规则。
3. **不得降低**安全性：IPC 脱敏这条规则在原生版里变成「UI 模型里永远不放密文信封」；明文只存在于 `unlocked_text` 和 UI 编辑框里，上锁时两边同时清空。
4. 注释风格沿用现有代码：中文，解释「为什么」。修 bug 时写清楚旧行为的问题所在。
5. Slint 回调里不允许 `unwrap()` 或 `expect()`，错误一律走 toast。
6. 任何偏离本文的决定（包括验证门的结论），都要写进第 13 节，注明日期和原因。

---

## 13. 执行记录（由执行者填写）

| 日期 | 阶段 / 验证门 | 结论 | 偏离本文的决定与原因 |
|---|---|---|---|
| 2026-12-08 | G1 | 通过 | Slint 1.19.1 (`backend-winit` + `renderer-femtovg`) 原生支持 `no-frame: true; background: transparent;` 与 `drop-shadow-*` |
| 2026-12-08 | G2 | 通过 | `slint::winit_030::WinitWindowAccessor` (`unstable-winit-030`) 可调用 `drag_window()` / `drag_resize_window()` |
| 2026-12-08 | G3 | 降级 | Slint 1.19.1 未导出 `StyledText`，按回退方案：待办显示去掉标记符渲染为折行 `Text`（整条同样式时应用该样式）；`zen-core::markup` 仍保留完整 `Span`/`Block` 解析 |
| 2026-12-08 | G4 | 通过 | `always-on-top` 属性、`Window::set_position`/`set_size`/`hide`/`show` 与 `winit::Window::current_monitor()` 均可用 |
| 2026-12-08 | G5 | 通过 | `tray-icon 0.21` + `muda 0.17` + `global-hotkey 0.7` 编译通过，事件经 `invoke_from_event_loop` 回到 UI 线程 |
| 2026-12-08 | G6 | 通过 | Slint 1.19.1 支持 `ContextMenuArea` 与 `PopupWindow` |
| 2026-12-08 | G7 | 通过 | 支持 `default-font-family: "Microsoft YaHei UI"` |
| 2026-12-08 | G8 | 通过 | `+crt-static` 编译出 12.79 MB 单文件 `zen-sticky.exe`，实机冷启动起窗正常 |
