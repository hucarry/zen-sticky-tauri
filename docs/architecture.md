# 系统架构与技术方案设计 (System Architecture)

本文档系统性地介绍 **Zen Sticky** 的软件架构、前后端分层设计、核心模块职责划分、状态管理机制、窗口控制体系与安全数据管道。

---

## 1. 总体架构拓扑

Zen Sticky 采用 **Tauri v2 + Vue 3 (Composition API) + TypeScript + Rust** 技术栈，将轻量级的前端 Web 交互体验与高性能、高安全性的系统原生 Rust 后端无缝结合。

```mermaid
flowchart TB
    subgraph UI_Layer ["前端展示层 (Frontend / Webview)"]
        direction TB
        AppVue["App.vue (根容器、顶层状态订阅与窗口停靠逻辑)"]
        
        subgraph Components ["Vue 3 组件树"]
            Sidebar["SidebarTabs (书签导航 & 右键菜单)"]
            Header["HeaderBar (顶栏与全局控制)"]
            Views["核心视图\n├── TodoView (待办清单 & 格式工具条)\n├── TimelineView (跨分类日程看板)\n├── MemoView (普通记事备忘)\n└── SecretView (Argon2id 加密私密)"]
            Modal["TimePickerModal (智能时间选择弹窗)"]
            Toast["ToastContainer (全局轻提示 & 错误告警)"]
        end
        
        subgraph Frontend_Lib ["工具模块库"]
            MarkupLib["markup.ts (富文本标记渲染)"]
            BlockFmt["blockformat.ts (选区快捷格式化)"]
            LocalDate["localdate.ts (本地时间格式化)"]
            Debounce["debounce.ts (防抖提交器)"]
        end

        APIService["api/tauri.ts (类型化 IPC 适配器 & 落盘失败排空)"]
    end

    subgraph IPC_Bridge ["IPC 通信桥梁 (Tauri Inter-Process Communication)"]
        InvokeHandler["tauri::invoke_handler\n(53 个强类型业务指令分发)"]
    end

    subgraph Native_Layer ["原生系统集成 (OS Native Integration)"]
        Tray["tray.rs (系统托盘驻留 & 开发者调试工具箱)"]
        WindowCtrl["窗口管理 (置顶、拖拽、几何持久化、贴边停靠)"]
    end

    subgraph Rust_Core ["后端核心层 (Rust Native Core)"]
        direction TB
        StateWrapper["AppStateWrapper\n(带 30 步脱敏快照 Undo 栈、会话密钥缓存与防爆破冷却门)"]
        
        subgraph Domain_Services ["领域业务模块"]
            Actions["actions.rs (纯函数状态变更与 Reducer)"]
            Crypto["crypto.rs (Argon2id + XChaCha20-Poly1305 加密引擎)"]
            DateTime["datetime.rs (多格式日期解析、预设与周期分桶)"]
            Migrate["migrate.rs (Schema 多版本无损迁移器)"]
            Storage["storage.rs (两代校验轮转备份与原子落盘)"]
        end
        
        FS[("本地文件系统 (zen_data.json / .bak / .bak.1)")]
    end

    AppVue --> Components
    Components --> APIService
    APIService --> InvokeHandler
    InvokeHandler --> StateWrapper
    Tray --> WindowCtrl
    Tray --> StateWrapper
    InvokeHandler --> WindowCtrl
    StateWrapper --> Actions
    Actions --> Crypto & DateTime & Migrate
    StateWrapper --> Storage
    Storage --> FS
```

---

## 2. 目录结构规范

```
zen-sticky-tauri/
├── .github/
│   └── workflows/
│       └── ci.yml                  # GitHub Actions 自动化 CI 流程 (Rust + Vue 检查)
├── docs/                           # 官方技术与架构文档库
│   ├── README.md                   # 文档库总索引
│   ├── architecture.md             # 系统架构设计规范
│   ├── api-reference.md            # Tauri IPC 接口详细定义
│   ├── data-storage-and-migration.md# 数据存储与迁移规范
│   ├── security.md                 # 密码学与私密便签安全
│   ├── ui-and-design-system.md     # UI/UX 设计与调色板规范
│   └── development-guide.md        # 开发调试与构建指南
├── src/                            # 前端源码 (Vue 3 + TypeScript)
│   ├── api/
│   │   ├── mock.ts                 # 纯前端浏览器调试 Mock 数据与 IPC 模拟
│   │   └── tauri.ts                # Tauri IPC 客户端封装与落盘异常自动排空
│   ├── components/                 # Vue 业务组件
│   │   ├── HeaderBar.vue           # 便签顶栏（拖拽区、置顶、主题切换、关闭/托盘）
│   │   ├── SidebarTabs.vue         # 拟物化实体书签侧栏导航与右键设置菜单
│   │   ├── TodoView.vue            # 待办清单视图（子任务、排序、完成状态、富文本）
│   │   ├── TimelineView.vue        # 日程时间轴视图（跨分类日程聚合、周期分桶）
│   │   ├── MemoView.vue            # 普通记事便签视图（防抖持久化）
│   │   ├── SecretView.vue          # 私密加密记事视图（密码保护、会话自动加锁）
│   │   ├── TimePickerModal.vue     # 日期时间选择器弹窗（月历网格、智能预设）
│   │   └── ToastContainer.vue      # 全局轻提示与错误告警浮层
│   ├── lib/                        # 核心工具库
│   │   ├── blockformat.ts          # 选区快捷富文本加粗/斜体/下划线格式化引擎
│   │   ├── debounce.ts             # 输入防抖包装器
│   │   ├── localdate.ts            # 本地日期格式化与时区转换
│   │   └── markup.ts               # 行内富文本标记解析渲染器
│   ├── styles/
│   │   └── theme.css               # 全局重置、字体、滚动条与主题 CSS 变量
│   ├── types/
│   │   └── index.ts                # 前后端通信 TypeScript 契约模型
│   ├── App.vue                     # 应用入口主组件（布局、窗口停靠、全局事件）
│   └── main.ts                     # 前端启动引导
├── src-tauri/                      # 后端源码 (Rust)
│   ├── capabilities/               # Tauri v2 权限策略声明
│   │   └── default.json
│   ├── icons/                      # 跨平台图标资源
│   ├── src/
│   │   ├── actions.rs              # 核心业务逻辑（纯函数状态修改器）
│   │   ├── commands.rs             # 53 个 Tauri 命令入口、防抖合并与参数解包
│   │   ├── crypto.rs               # 密码学模块（Argon2id + XChaCha20Poly1305 + Zeroize）
│   │   ├── datetime.rs             # 日期推算、格式解析与时间轴分桶
│   │   ├── lib.rs                  # Tauri 运行时构建、窗口初始化与托盘挂载
│   │   ├── main.rs                 # 原生程序主入口
│   │   ├── migrate.rs              # 数据格式向下兼容升级器 (v1/v2 -> v3)
│   │   ├── models.rs               # 核心数据结构定义与调色板常数
│   │   ├── storage.rs              # 数据持久化、两代轮转备份与灾难恢复
│   │   └── tray.rs                 # 系统托盘图标、托盘菜单与开发者调试工具箱
│   ├── Cargo.toml                  # Rust 依赖与发布编译优化配置
│   └── tauri.conf.json             # Tauri 窗口与安全策略配置
├── package.json                    # 前端依赖与构建命令配置
└── vite.config.ts                  # Vite 编译、端口 (8080) 与热重载配置
```

---

## 3. 核心分层设计

### 3.1 前端响应式层 (Frontend)
- **单一真值来源**：前端通过全局 `state` 驱动视图，所有数据变更均经由 `api/tauri.ts` 派发至 Rust 后端，并在成功后接收最新的 `AppState` 刷新响应式变量。
- **无状态组件与事件驱动**：各个子视图（`TodoView`、`MemoView` 等）通过 `props` 获取分类数据，通过 `emits` 将用户意图上报至 `App.vue` 统一分发。
- **落盘异常即时感知**：前端在每次 IPC 返回后自动触发 `take_save_error` 轮询，若后台磁盘写入发生异常，立刻通过 `onSaveFailure` 轻提示告知用户，杜绝数据假保存。
- **双模开发支持**：`api/tauri.ts` 中内置了环境探测；若在无原生环境的标准浏览器中打开，会自动触发 `mock.ts`，保证脱离 Tauri 后端时 UI 仍可完全可测。

### 3.2 IPC 桥接与数据隔离层 (Tauri IPC)
- 使用 Tauri v2 标准的 `tauri::command` 宏。
- 前后端使用严格对齐的 **JSON 强类型契约**，由 Serde（Rust）与 TypeScript 接口共同约束。
- **IPC 载荷安全脱敏 (`for_ipc()`)**：密文信封（`salt` / `nonce` / `ciphertext`）与私密明文绝对不会混入常规 IPC 状态载荷中。前端仅接收 `pin_is_set` 与 `is_unlocked` 派生布尔状态，私密明文只在显式调用 `unlock_secret` 或 `get_secret_text` 时按需过桥。

### 3.3 后端核心层 (Backend)
- **线程安全的全局状态管理**：使用 `AppStateWrapper`，内含 `Mutex<AppState>`、最大容量为 30 的 `Mutex<Vec<AppState>>` 脱敏快照栈、`UnlockGate` 冷却门与 `session_keys` 会话密钥缓存。
- **纯函数状态流变 (`actions.rs`)**：业务逻辑与 I/O 彻底分离，便于编写完备的单测。
- **零泄漏内存保护 (`crypto.rs`)**：私密数据仅在会话内存中解密，落盘时自动过滤为 `None`，并在锁定时调用 `Zeroize` 彻底擦除内存。

---

## 4. 状态流转、撤销与防抖合并机制

### 4.1 常规命令执行管道 (`mutate_and_save`)

```mermaid
sequenceDiagram
    autonumber
    participant UI as 前端 Vue 组件
    participant IPC as Tauri Commands
    participant Wrapper as AppStateWrapper
    participant Actions as actions.rs (Reducer)
    participant Storage as storage.rs (原子落盘)

    UI->>IPC: 调用操作指令 (如 add_todo / toggle_todo)
    IPC->>Wrapper: snapshot_for_undo() (推入脱敏历史快照, 上限30)
    IPC->>Wrapper: 获取 state.lock() 写锁
    IPC->>Actions: 执行纯函数业务逻辑 (变更状态)
    IPC->>Storage: save_app_state (执行原子写入 .tmp -> 两代备份轮转 -> 重命名)
    IPC-->>UI: 返回最新脱敏后的 AppState 数据 (for_ipc)
    UI->>IPC: take_save_error (排空检查落盘错误)
    UI->>UI: 触发响应式刷新，重新渲染
```

### 4.2 防抖输入的撤销合并 (`mutate_and_save_coalesced`)
在备忘录正文或待办文本连续输入场景下，若每次防抖落盘（如 400ms）都压入一份独立快照，会导致 30 步撤销栈在十几秒内被打字填满。
- **合并窗口 (`UNDO_COALESCE_WINDOW = 3s`)**：同一 `tag`（绑定对象 ID）在 3 秒内的连续输入只在撤销栈保留输入前的最初状态。
- **最长合并限制 (`UNDO_COALESCE_MAX_RUN = 20s`)**：连续输入超过 20 秒时强制开启新的一步撤销，防止单次撤销回退过长时间的内容。

### 4.3 撤销 (Undo) 流程：
1. 调用 `pop_undo()` 从脱敏快照栈弹出上一次状态；
2. 清空所有会话密钥（`forget_all_session_keys`），私密便签回到锁定态；
3. 将当前活跃状态替换为快照状态并持久化落盘；
4. 返回 `for_ipc()` 状态给前端重新渲染。

---

## 5. 窗口系统、边缘停靠与原生托盘集成

### 5.1 窗口几何保存与恢复
- **无边框半透明窗口**：配置 `tauri.conf.json` 中 `"decorations": false`, `"transparent": true`, `"shadow": true`。
- **几何记忆**：用户移动或调整窗口尺寸后，通过 `save_window_geometry` 将物理坐标 `(x, y)` 与尺寸持久化；程序下次启动时自动定位至上次退出的物理屏幕位置。
- **开机置顶恢复**：启动时后端主动读取 `is_pinned` 并调用 `window.set_always_on_top(true)`，防止界面置顶图标与实际窗口行为不一致。

### 5.2 屏幕边缘吸附与自动收起 (Docking)
- **边缘感应**：通过 `get_window_dock_info` 获取当前显示器分辨率与窗口边缘间距（感应阈值为 65px）。
- **靠边折叠**：当便签紧贴屏幕左/右边缘时，窗口可折叠为仅露出书签标签栏的紧凑条状形态（`collapsed`）；鼠标悬浮时自动滑出展开（`expanded`），鼠标离开后自动收起。
- **宽度记忆恢复**：折叠时记录原始物理展开宽度（`EXPANDED_WIDTH_PX`），展开时恢复用户调整过的尺寸，而非硬编码重置。

### 5.3 系统托盘常驻与开发者工具箱 (`tray.rs`)
- **后台常驻**：点击窗口右上角关闭按钮或按下 `Alt+F4` 时，窗口触发 `hide()` 隐藏至系统托盘，防止便签误关丢失。
- **托盘菜单功能**：
  - 👁️ 显示 / 隐藏便签
  - 📌 切换窗口置顶
  - 🔒 一键锁定私密便签
  - 🛠️ **开发者调试菜单**（可在托盘随时开关）：
    - 🔍 打开 DevTools 调试控制台
    - 🔄 强制重载前端页面 (Reload)
    - 📁 打开数据存储目录 (Explorer)
    - 🌱 重置为初始数据
    - 🪟 复位窗口位置与尺寸 (328x440 居中)
