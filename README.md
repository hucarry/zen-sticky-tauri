# Zen Sticky (极简桌面便签)

<div align="center">

![Zen Sticky](https://img.shields.io/badge/Tauri-v2.0-24C8D8?style=flat-square&logo=tauri&logoColor=white)
![Vue](https://img.shields.io/badge/Vue-3.5-4FC08D?style=flat-square&logo=vue.js&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-3178C6?style=flat-square&logo=typescript&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust&logoColor=white)
![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)

**一款基于 Tauri v2 + Rust + Vue 3 + TypeScript 构建的超轻量、高安全、原生质感的桌面便签与时间轴小部件**

[功能特性](#-功能特性) • [技术架构](#-技术架构) • [快速上手](#-快速上手) • [开发文档](#-开发文档) • [安全设计](#-安全设计)

<br/>

<div align="center">

<img src="./docs/assets/zen-sticky-carousel.gif" alt="Zen Sticky 界面轮播演示" width="400" style="border-radius: 14px; box-shadow: 0 12px 36px rgba(0,0,0,0.18);" />

<br/><br/>

<details>
<summary><b>🔍 点击展开查看 4 大视图高清静态截图</b></summary>
<br/>

| 📋 待办清单视图 (`Todo`) | ◷ 日程时间轴看板 (`Timeline`) |
| :---: | :---: |
| <img src="./docs/assets/待办事项.png" alt="待办清单" width="340" style="border-radius: 8px; box-shadow: 0 4px 16px rgba(0,0,0,0.1);" /> | <img src="./docs/assets/时间轴.png" alt="日程时间轴" width="340" style="border-radius: 8px; box-shadow: 0 4px 16px rgba(0,0,0,0.1);" /> |
| **✎ 极简记事备忘 (`Memo`)** | **🔒 密码学私密便签 (`Secret`)** |
| <img src="./docs/assets/记事本.png" alt="记事备忘" width="340" style="border-radius: 8px; box-shadow: 0 4px 16px rgba(0,0,0,0.1);" /> | <img src="./docs/assets/私密.png" alt="私密加密便签" width="340" style="border-radius: 8px; box-shadow: 0 4px 16px rgba(0,0,0,0.1);" /> |

</details>

</div>

</div>

---

## 📖 项目简介

**Zen Sticky** 旨在提供一种非侵入式、极简且高效的桌面常驻效率工具。结合了 Rust 的原生级性能与内存安全性，以及 Vue 3 现代响应式界面的流畅交互体验。支持无边框亚克力/拟物便签贴纸风格、左侧凸出实体书签切换、多层级待办事项、跨分类时间轴看板，以及基于现代密码学（Argon2id + XChaCha20-Poly1305）的私密备忘录。

---

## ✨ 核心功能

### 1. 📋 多功能分类便签系统
- **待办清单 (Todo)**：
  - 支持多级子任务（Subtasks）折叠与进度统计
  - 自定义到期时间与快捷时间预设（今天 18:00、明天、周末、下周等）
  - 事项置顶、手动拖拽排序、批量清理已完成
  - 行内标记与富文本支持（粗体 `**`、删除线 `~~`、下划线 `++`、波浪高亮 `~`）
- **日程时间轴 (Timeline)**：
  - 自动跨分类聚合所有设置了截止日期的任务
  - 按时间维度分桶筛选（全部、今天、明天、本周、本月）
  - 动态渲染时间指示圆点与到期状态徽标
- **记事备忘 (Normal)**：
  - 极简自由文本备忘，实时自动落盘保存
- **私密备忘 (Secret)**：
  - 银行级端到端本地加密存储
  - 密码学 PIN 码保护与动态密钥派生，内存敏感数据即时擦除（Zeroize）

### 2. 🎨 极致的 UI/UX 体验
- **拟物化实体书签侧栏**：左侧凸出标签页，支持分类拖拽重排与快速新建/重命名/删除
- **7 套精心调配的主题配色**：极简白、暖阳纸、静谧蓝、浅薄荷、浅薰紫、暗夜黑、隐私红
- **无边框与原生桌面集成**：
  - 窗口半透明与阴影贴合桌面
  - 顶栏/底栏自由拖拽移动窗口
  - 快捷窗口置顶钉住（Always On Top）
  - 30 步原子级撤销栈（Undo）

### 3. 🛸 系统托盘与开发者调试工具箱
- **系统托盘常驻与快捷控制**：
  - 左键单击托盘图标一键切换显示/隐藏并聚焦窗口
  - 右上角关闭自动隐藏至托盘后台常驻
  - 右键托盘菜单：显隐切换、窗口置顶、私密便签一键上锁、退出应用
- **🛠️ 开发者调试工具箱（子菜单可动态开关）**：
  - 打开 DevTools 调试控制台 (`window.open_devtools()`)
  - 强制重载前端页面 (`Reload`)
  - 一键打开数据存储目录（Windows 资源管理器定位 `%APPDATA%\ZenSticky`）
  - 一键重置为种子示例数据 (Reset to Seed) 并自动向前端广播同步
  - 窗口位置与尺寸居中复位 (328 × 440)
  - 控制台打印当前 State JSON
  - 托盘提供「🛠️ 启用调试菜单」切换开关，支持随时开启或隐藏调试入口

---

## 🏗️ 技术架构

```mermaid
graph TB
    subgraph Frontend [前端界面层 - Vue 3 / TypeScript / Vite]
        App[App.vue 主容器]
        Sidebar[SidebarTabs 书签侧栏]
        Header[HeaderBar 顶栏与控制]
        Views[视图层: Todo / Timeline / Memo / Secret]
        Modal[TimePickerModal 时间选择器]
        API[api/tauri.ts - IPC 通信封装]
    end

    subgraph IPC [Tauri v2 IPC 协议桥梁]
        IPCBridge[tauri::generate_handler! 53 个 Commands]
    end

    subgraph Backend [后端核心层 - Rust 2021]
        AppState[AppState & 30级 Undo 栈]
        Actions[actions.rs 纯函数状态流变]
        Storage[storage.rs 原子化落盘与自动容灾]
        Crypto[crypto.rs Argon2id + XChaCha20Poly1305]
        DateTime[datetime.rs 智能日期推算与时间桶]
        Markup[markup.rs 行内标记解析]
        Migrate[migrate.rs Schema v1/v2/v3 兼容迁移]
    end

    App --> Views & Sidebar & Header & Modal
    Views --> API
    API --> IPCBridge
    IPCBridge --> AppState
    AppState --> Actions
    Actions --> Storage & Crypto & DateTime & Markup & Migrate
```

---

## 🚀 快速上手

### 环境准备
- [Node.js](https://nodejs.org/) (>= 18.0.0)
- [Rust & Cargo](https://www.rust-lang.org/) (stable, 2021 edition)
- C++ 编译工具链（Windows 下需安装 [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)）

### 安装与运行

1. **克隆项目并安装前端依赖**
   ```bash
   git clone <repo-url> zen-sticky-tauri
   cd zen-sticky-tauri
   npm install
   ```

2. **以开发模式启动（Vite 热重载 + Tauri 原生窗口）**
   ```bash
   npm run tauri dev
   ```

3. **仅启动前端 Web 调试**
   ```bash
   npm run dev
   ```

4. **构建生产版本安装包/可执行文件**
   ```bash
   npm run tauri build
   ```
   构建产物将输出在 `src-tauri/target/release/` 目录下。

---

## 📚 详细开发文档 (`docs/`)

为便于深度二次开发与架构维护，我们在 [`docs/`](./docs) 目录下提供了完整的技术文档：

- 🏛️ [系统架构与技术选型 (`docs/architecture.md`)](./docs/architecture.md)：全面解析前后端通信、模块分层与状态流转。
- 🔌 [Tauri IPC 指令接口规范 (`docs/api-reference.md`)](./docs/api-reference.md)：详细列举 53 个 Tauri Command 参数、返回值与调用范例。
- 💾 [数据存储与版本迁移机制 (`docs/data-storage-and-migration.md`)](file:///e:/Desktop/zen-sticky-tauri/docs/data-storage-and-migration.md)：Schema 结构、原子写入、数据备份与容灾恢复。
- 🔐 [私密便签与密码学安全设计 (`docs/security.md`)](file:///e:/Desktop/zen-sticky-tauri/docs/security.md)：Argon2id 密钥派生、XChaCha20-Poly1305 认证加密及内存安全设计。
- 🎨 [UI 设计系统与交互规范 (`docs/ui-and-design-system.md`)](file:///e:/Desktop/zen-sticky-tauri/docs/ui-and-design-system.md)：7套调色板定义、窗口几何管理、书签组件与微交互。
- 🛠️ [开发、构建与测试指南 (`docs/development-guide.md`)](file:///e:/Desktop/zen-sticky-tauri/docs/development-guide.md)：开发规范、单元测试执行、发布打包与常见问题排查。

---

## 🔒 安全设计亮点

- **密文信封机制**：私密分类在落盘时仅保存包含 `salt`、`nonce` 和 `ciphertext` 的 `SecretBox` 信封，密钥绝不持久化。
- **抗爆破能力**：使用行业标准的 **Argon2id** 算法派生 256 位密钥，能有效抵御 GPU/ASIC 离线暴力破解。
- **AEAD 认证加密**：使用 **XChaCha20-Poly1305** 算法，一旦密文或数据被篡改，解密时将立即识别并拒绝。
- **内存安全擦除**：借助 Rust 的 `zeroize` 特性，在锁定或离开作用域时主动覆写擦除明文与 PIN 码内存。

---

## 📄 开源协议

本项目采用 [MIT License](LICENSE) 开源协议。
