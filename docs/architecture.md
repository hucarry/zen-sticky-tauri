# 系统架构与技术方案设计 (System Architecture)

本文档系统性地介绍 **Zen Sticky** 的软件架构、前后端分层设计、核心模块职责划分、状态管理机制及窗口控制体系。

---

## 1. 总体架构拓扑

Zen Sticky 采用 **Tauri v2 + Vue 3 (Composition API) + TypeScript + Rust** 技术栈，将轻量级的前端 Web 交互体验与高性能、高安全性的系统原生 Rust 后端无缝结合。

```mermaid
flowchart TB
    subgraph UI_Layer ["前端展示层 (Frontend / Webview)"]
        direction TB
        AppVue["App.vue (根容器与顶层状态订阅)"]
        
        subgraph Components ["Vue 3 组件树"]
            Sidebar["SidebarTabs (书签导航)"]
            Header["HeaderBar (顶栏与全局操作)"]
            Views["核心视图\n├── TodoView (待办清单)\n├── TimelineView (时间轴)\n├── MemoView (记事备忘)\n└── SecretView (加密私密)"]
            Modal["TimePickerModal (时间选择弹窗)"]
            Toast["ToastContainer (消息通知)"]
        end
        
        APIService["api/tauri.ts (类型化 IPC 适配器)"]
    end

    subgraph IPC_Bridge ["IPC 通信桥梁 (Tauri Inter-Process Communication)"]
        InvokeHandler["tauri::invoke_handler\n(40+ 业务命令分发)"]
    end

    subgraph Rust_Core ["后端核心层 (Rust Native Core)"]
        direction TB
        StateWrapper["AppStateWrapper\n(带 30 步快照 Undo 栈的 Mutex 同步上下文)"]
        
        subgraph Domain_Services ["领域业务模块"]
            Actions["actions.rs (纯函数状态变更与 Reducer)"]
            Crypto["crypto.rs (Argon2id + XChaCha20-Poly1305 加密引擎)"]
            DateTime["datetime.rs (多格式日期解析、预设与周期分桶)"]
            Markup["markup.rs (便签行内语法解析引擎)"]
            Migrate["migrate.rs (Schema 多版本无损迁移器)"]
            Storage["storage.rs (原子化文件落盘与灾难恢复)"]
        end
        
        FS[("本地文件系统 (zen_data.json / .bak)")]
    end

    AppVue --> Components
    Components --> APIService
    APIService --> InvokeHandler
    InvokeHandler --> StateWrapper
    StateWrapper --> Actions
    Actions --> Crypto & DateTime & Markup & Migrate
    Actions --> Storage
    Storage --> FS
```

---

## 2. 目录结构规范

```
zen-sticky-tauri/
├── docs/                           # 官方技术与架构文档库
│   ├── architecture.md             # 系统架构设计规范
│   ├── api-reference.md            # Tauri IPC 接口详细定义
│   ├── data-storage-and-migration.md# 数据存储与迁移规范
│   ├── security.md                 # 密码学与私密便签安全
│   ├── ui-and-design-system.md     # UI/UX 设计与调色板规范
│   └── development-guide.md        # 开发调试与构建指南
├── src/                            # 前端源码 (Vue 3 + TypeScript)
│   ├── api/
│   │   └── tauri.ts                # Tauri IPC API 客户端调用封装
│   ├── components/                 # Vue 业务组件
│   │   ├── HeaderBar.vue           # 便签顶栏（拖拽区、置顶、主题切换、关闭）
│   │   ├── SidebarTabs.vue         # 拟物化实体书签侧栏导航
│   │   ├── TodoView.vue            # 待办清单视图（子任务、排序、完成状态）
│   │   ├── TimelineView.vue        # 日程时间轴视图（跨分类日程聚合）
│   │   ├── MemoView.vue            # 普通记事便签视图
│   │   ├── SecretView.vue          # 私密加密记事视图
│   │   ├── TimePickerModal.vue     # 日期时间选择器抽屉/弹窗
│   │   └── ToastContainer.vue      # 全局轻提示组件
│   ├── styles/                     # 样式定义
│   │   ├── theme.css               # 主题变量与动态样式
│   │   └── styles.css              # 全局原子类与拟物化质感样式
│   ├── types/
│   │   └── index.ts                # 前后端通信 TypeScript 契约模型
│   ├── App.vue                     # 应用入口主组件
│   └── main.ts                     # 前端启动引导
├── src-tauri/                      # 后端源码 (Rust)
│   ├── capabilities/               # Tauri v2 权限策略声明
│   │   └── default.json
│   ├── icons/                      # 跨平台图标资源
│   ├── src/
│   │   ├── actions.rs              # 核心业务逻辑（纯函数状态修改器）
│   │   ├── commands.rs             # Tauri 命令入口、参数解包与响应包装
│   │   ├── crypto.rs               # 密码学模块（Argon2id + XChaCha20Poly1305 + Zeroize）
│   │   ├── datetime.rs             # 日期推算、格式解析与时间轴分桶
│   │   ├── lib.rs                  # Tauri 运行时构建与命令挂载
│   │   ├── main.rs                 # 原生程序主入口
│   │   ├── markup.rs               # 行内富文本标记解析器
│   │   ├── migrate.rs              # 数据格式向下兼容升级器 (v1/v2 -> v3)
│   │   ├── models.rs               # 核心数据结构定义与调色板常数
│   │   └── storage.rs              # 数据持久化、原子写入与备份回退
│   ├── Cargo.toml                  # Rust 依赖与发布优化配置
│   └── tauri.conf.json             # Tauri 窗口与安全策略配置
├── package.json                    # 前端依赖配置
└── vite.config.ts                  # Vite 编译与热重载配置
```

---

## 3. 核心分层设计

### 3.1 前端响应式层 (Frontend)
- **单一真值来源**：前端通过全局 `state` 驱动视图，所有数据变更均经由 `api/tauri.ts` 派发至 Rust 后端，并在成功后接收最新的 `AppState` 刷新响应式变量。
- **无状态组件与事件驱动**：各个子视图（`TodoView`、`MemoView` 等）通过 `props` 获取分类数据，通过 `emits` 将用户意图上报至 `App.vue` 统一分发。
- **降级支持**：`api/tauri.ts` 中内置了环境探测；若在无原生环境的标准浏览器中打开，会自动触发 Mock 打印，保证前端 UI 开发调试的高效性。

### 3.2 IPC 桥接层 (Tauri IPC)
- 使用 Tauri v2 标准的 `tauri::command` 宏。
- 前后端使用严格对齐的 **JSON 强类型契约**，由 Serde（Rust）与 TypeScript 接口共同约束。
- 所有的状态写入操作均在 Rust 端通过 `mutate_and_save` 管道统一处理，保证快照存档、业务逻辑执行、持久化落盘三步操作的一致性。

### 3.3 后端核心层 (Backend)
- **线程安全的全局状态管理**：使用 `AppStateWrapper`，内含 `Mutex<AppState>` 以及最大容量为 30 的 `Mutex<Vec<AppState>>` 撤销快照栈。
- **纯函数状态流变 (`actions.rs`)**：业务逻辑与 I/O 彻底分离，便于编写完备的单测。
- **零泄漏内存保护 (`crypto.rs`)**：私密数据仅在会话内存中解密，落盘时自动过滤为 `None`，并在锁定时调用 `Zeroize` 彻底擦除内存。

---

## 4. 状态流转与 Undo 机制

应用中几乎所有涉及数据修改的命令均经过统一的管道：

```mermaid
sequenceDiagram
    autonumber
    participant UI as 前端 Vue 组件
    participant IPC as Tauri Commands
    participant Wrapper as AppStateWrapper
    participant Actions as actions.rs (Reducer)
    participant Storage as storage.rs (原子落盘)

    UI->>IPC: 调用操作指令 (如 add_todo / toggle_todo)
    IPC->>Wrapper: snapshot_for_undo() (推入历史快照, 上限30)
    IPC->>Wrapper: 获取 state.lock() 写锁
    IPC->>Actions: 执行纯函数业务逻辑 (变更不可变数据)
    IPC->>Storage: save_app_state (执行原子写入 .tmp -> 重命名)
    IPC-->>UI: 返回最新完整的 AppState 数据
    UI->>UI: 触发响应式刷新，重新渲染
```

### 撤销 (Undo) 流程：
当用户触发 `undo` 命令时：
1. 从 `undo_stack` 中弹出最近的一个 `AppState` 快照；
2. 将当前活跃状态替换为快照状态；
3. 执行 `storage::save_app_state` 落盘；
4. 返回给前端渲染，恢复先前的界面数据。

---

## 5. 窗口系统与原生集成

- **无边框半透明窗口**：
  配置 `tauri.conf.json` 中 `"decorations": false`, `"transparent": true`, `"shadow": true`，使便签呈现贴合桌面的实体便利贴质感。
- **原生拖拽移动**：
  在顶栏 `HeaderBar` 与底栏 `Footer` 元素上标记 `data-tauri-drag-region` 属性，并绑定 `startDragging` 事件调用 `tauri::Window::start_dragging`，实现丝滑流畅的无边框窗体拖动。
- **窗口置顶控制**：
  通过 `toggle_pin` 指令调用 `window.set_always_on_top(!current_pin)`，并同步更新后端状态，便签重启后仍能保持置顶设置。
