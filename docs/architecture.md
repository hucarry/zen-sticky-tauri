# 系统架构与技术方案设计 (System Architecture)

**Zen Sticky** 采用纯 **Rust + Slint 1.19** Cargo Workspace 架构，零 WebView / 外部运行时依赖，通过静态链接 CRT 构建单文件原生桌面应用。

---

## 1. Cargo Workspace 目录结构

```text
zen-sticky/
├── Cargo.toml                        # Workspace 根配置与 Release LTO 优化
├── .cargo/config.toml                # +crt-static 静态链接配置
├── crates/zen-core/                  # 纯 Rust 领域核心层（零 GUI 依赖）
│   └── src/
│       ├── models.rs                 # AppState / Category / TodoItem / PALETTES
│       ├── actions.rs                # 纯函数状态修改器
│       ├── store.rs                  # Store（30 步撤销栈、防抖合并、150ms 合并写盘线程）
│       ├── secret.rs                 # 三段式异步 KDF（prepare -> run -> commit）
│       ├── crypto.rs                 # Argon2id + XChaCha20-Poly1305 + Zeroize
│       ├── datetime.rs               # 多格式日期解析、预设与时间轴分桶
│       ├── timeline.rs               # 时间轴分组组装
│       ├── notify.rs                 # 到期通知筛选与去重
│       ├── migrate.rs                # Schema v1/v2/v3 兼容迁移器
│       ├── storage.rs                # 两代轮转校验备份 + 原子 fsync 落盘
│       ├── markup.rs                 # 行内标记与块级 Markdown 解析
│       ├── blockformat.rs            # UTF-8 字节偏移选区格式化
│       └── settings.rs               # UI 偏好设置（如贴边自动隐藏）
└── apps/zen-sticky/                  # Slint 原生桌面程序
    ├── build.rs                      # 编译 ui/app.slint 与嵌入 app.ico
    ├── assets/icons/                 # Lucide SVG 图标（ISC）
    ├── ui/                           # Slint 界面文件
    │   ├── app.slint                 # MainWindow 根窗口与停靠镜像布局
    │   ├── theme.slint               # 设计 Token 与动态主题变量
    │   ├── types.slint               # VM 结构体定义
    │   ├── bridge.slint              # 全局 Bridge（状态属性 + 回调契约）
    │   ├── widgets/common.slint      # 通用图标按钮与 Toast 浮层
    │   └── views/                    # 业务视图与抽屉弹窗
    └── src/
        ├── main.rs                   # 单实例锁 -> 启动事件循环
        ├── app.rs                    # 组装 Store、VM、定时刷新与平台服务
        ├── vm.rs                     # 按 id 增量同步 VecModel
        ├── handlers.rs               # Bridge 回调实现与后台 KDF/文件线程调度
        ├── debounce.rs               # 基于 slint::Timer 的 UI 线程防抖器
        └── platform/                 # 窗口、贴边停靠、托盘、全局热键、开机自启、通知、文件框
```

---

## 2. 线程模型与数据流

- **UI 线程（Slint 事件循环）**：唯一允许操作 Slint 对象和 `ViewModel` 的线程。所有常规操作（添加/勾选待办、切换标签）直接同步调用 `Store`，微秒级完成并按 id 增量刷新 `VecModel`。
- **后台写盘线程 (`zen-persist-worker`)**：`Store::schedule_persist()` 合并 150ms 内的连续修改，在后台执行 `sanitized_for_disk()` + 原子写盘 + `fsync`，不阻塞界面拖动与重绘。
- **KDF Worker 线程**：`secret.rs` 将加解密拆分为 `prepare`（UI 线程拿锁拷贝信封）→ `run`（worker 线程执行 Argon2id）→ `commit`（经 `slint::invoke_from_event_loop` 回到 UI 线程校验并提交）。
- **到期提醒线程 (`zen-due-notifier`)**：每 60 秒扫描未来 5 分钟内刚到期的未完成待办，经 Windows 原生 Toast 通知弹出提醒。
