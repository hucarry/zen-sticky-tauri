# Zen Sticky (极简桌面便签)

<div align="center">

![Rust](https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust&logoColor=white)
![Slint](https://img.shields.io/badge/Slint-1.19-2379F4?style=flat-square)
![Platform](https://img.shields.io/badge/Windows-x64-0078D6?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)

**一款纯 Rust + Slint 构建的零外部运行时依赖、超轻量、高安全的原生桌面便签与日程时间轴工具**

[功能特性](#-功能特性) • [技术架构](#-技术架构) • [快速上手](#-快速上手) • [开发文档](#-开发文档) • [安全设计](#-安全设计)

</div>

---

## 📖 项目简介

**Zen Sticky** 是一款非侵入式的桌面常驻效率工具。全栈基于 **Rust + Slint** 原生构建，静态链接 CRT，**双击单文件 exe 即可运行，无需安装任何系统运行时**。

支持无边框透明圆角便签、左侧实体书签拖拽排序、多层级待办事项、跨分类日程时间轴、Markdown 记事，以及基于 **Argon2id + XChaCha20-Poly1305** 的私密备忘录。

---

## ✨ 核心功能

### 1. 📋 多功能分类便签系统
- **待办清单 (`Todo`)**：
  - 多级子任务（Subtasks）折叠与进度统计
  - 自定义截止时间与快捷预设，到点自动弹出 Windows 原生系统通知
  - 事项置顶、悬停拖拽排序、批量清理已完成
  - 行内标记快捷格式化（粗体 `**`、斜体 `*`、下划线 `++`、波浪线 `~`、删除线 `~~`）
- **日程时间轴 (`Timeline`)**：
  - 自动跨分类聚合所有设置了截止时间的待办
  - 按周期（全部 / 今日 / 本周 / 本月）与来源分类双维筛选
  - 支持直接切换待办所属分类或修改截止时间
- **记事备忘 (`Normal`)**：
  - 支持 Markdown 源码编辑与块级结构预览切换（400ms 防抖自动落盘）
- **私密备忘 (`Secret`)**：
  - 端到端本地加密存储（PIN 至少 4 位，400ms 自动解锁，支持输错冷却门）
  - 切换分类或手动锁定时立即在内存中用 `zeroize` 擦除明文与会话密钥

### 2. 🎨 原生窗口与桌面集成
- **实体书签侧栏**：左侧凸出标签页，支持拖动调整顺序、右键改名与切换主题、快速隐藏/恢复
- **7 套主题配色**：极简白、素雅纸、冷萃蓝、松石青、灰岩紫、暗夜黑、暗绯红
- **贴边自动隐藏 & 置顶**：拖向屏幕左/右边缘自动收起，鼠标移入展开；支持 Always On Top 置顶记忆与 30 步撤销栈（`Ctrl+Z`）
- **全局快捷键 & 单实例保护**：`Ctrl + Alt + Space` 随时呼出 / 隐藏；防止多实例互相覆盖数据
- **系统托盘常驻**：左键单击切换显隐，右键支持置顶、锁定私密、开机自动启动、重置数据与调试工具

---

## 🏗️ 技术架构

```mermaid
flowchart TB
    subgraph App ["apps/zen-sticky (Slint 原生桌面端)"]
        UI["Slint 1.19 UI (app.slint / views / widgets)"]
        VM["vm.rs (增量 VecModel 同步)"]
        Handlers["handlers.rs (防抖、KDF worker 调度、Toast)"]
        Platform["platform/ (窗口、贴边停靠、托盘、热键、自启、通知、单实例)"]
    end

    subgraph Core ["crates/zen-core (纯 Rust 核心库，零 GUI 依赖)"]
        Store["store.rs (状态管理、30步撤销栈、150ms 后台合并写盘)"]
        Secret["secret.rs (三段式 prepare/run/commit 密钥流)"]
        Actions["actions.rs (纯函数状态变更)"]
        Crypto["crypto.rs (Argon2id + XChaCha20-Poly1305 + Zeroize)"]
        Storage["storage.rs (两代轮转备份 + 原子 fsync 落盘)"]
        Migrate["migrate.rs (Schema 多版本迁移)"]
        Markup["markup.rs & blockformat.rs (行内/块级解析与选区格式化)"]
    end

    UI <--> VM & Handlers
    Handlers --> Store & Secret
    Platform --> Store & UI
    Store --> Actions & Storage & Crypto & Migrate
```

---

## 🚀 快速上手

### 环境准备
- [Rust & Cargo](https://www.rust-lang.org/) (stable, 2021 edition)
- Windows 下需安装 [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

### 运行与构建

1. **运行单元测试与代码检查**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

2. **开发模式启动**
   ```bash
   cargo run -p zen-sticky
   ```

3. **构建 Release 单文件绿色版（静态 CRT）**
   ```bash
   cargo build -p zen-sticky --release
   ```
   产物输出在 `target/release/zen-sticky.exe`。

---

## 📚 技术文档 (`docs/`)

- 🏛️ [系统架构设计 (`docs/architecture.md`)](./docs/architecture.md)
- 💾 [数据存储与版本迁移 (`docs/data-storage-and-migration.md`)](./docs/data-storage-and-migration.md)
- 🔐 [私密便签与密码学安全 (`docs/security.md`)](./docs/security.md)
- 🎨 [UI 设计系统与交互规范 (`docs/ui-and-design-system.md`)](./docs/ui-and-design-system.md)
- ⚡ [性能测试与预算记录 (`docs/performance.md`)](./docs/performance.md)
- 🛠️ [开发、构建与测试指南 (`docs/development-guide.md`)](./docs/development-guide.md)

---

## 🔒 安全设计亮点

- **密文信封机制**：私密分类在落盘时仅保存包含 `salt`、`nonce` 和 `ciphertext` 的 `SecretBox` 信封，密钥绝不持久化。
- **抗爆破能力**：使用 **Argon2id** 派生 256 位密钥，并在 UI 解锁流程中内置连续错误指数冷却门。
- **AEAD 认证加密**：使用 **XChaCha20-Poly1305**，一旦密文被篡改，解密立即拒绝。
- **内存安全擦除**：借助 `zeroize` 在锁定时主动覆写擦除明文与 PIN 码内存。

---

## 📄 开源协议与归属

- 本项目采用 [MIT License](LICENSE) 开源协议。
- GUI 框架采用 [Slint](https://slint.dev/)（Royalty-free License），图标采用 [Lucide](https://lucide.dev/)（ISC License）。
