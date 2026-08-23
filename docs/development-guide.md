# 开发、构建与测试指南 (Development & Build Guide)

本文档为 **Zen Sticky** 的贡献者与二次开发者提供完整的开发环境准备、本地运行、前端与 Rust 双端测试、代码规范检查、打包发布及常见问题排查指引。

---

## 1. 开发环境要求

在开始开发前，请确保本地计算机已安装以下基础工具链：

| 组件 | 版本要求 | 作用说明 |
| :--- | :--- | :--- |
| **Node.js** | `>= 18.0.0` (推荐 LTS) | 前端构建与 npm 包管理 |
| **Rust & Cargo** | `stable` (2021 edition) | 后端原生逻辑编译与 Tauri 运行时 |
| **C++ 构建工具链** | Windows MSVC / GCC / Clang | 本地 Native 二进制库编译 |
| **WebView2 运行时** | Windows 10/11 内置 | 前端界面渲染引擎 (Windows) |

### 平台专属依赖安装：

#### Windows:
1. 下载并安装 [Visual Studio 生成工具 (Build Tools)](https://visualstudio.microsoft.com/visual-cpp-build-tools/)，勾选 **“使用 C++ 的桌面开发”**。
2. 安装 Rust：访问 [rustup.rs](https://rustup.rs/) 下载并运行 `rustup-init.exe`。

#### macOS:
```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

#### Linux (Ubuntu / Debian):
```bash
sudo apt update
sudo apt install -y build-essential curl wget file libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

---

## 2. 本地开发工作流

### 2.1 安装前端依赖
```bash
cd zen-sticky-tauri
npm install
```

### 2.2 启动全功能桌面开发模式 (推荐)
```bash
npm run tauri dev
```
此命令会同时启动 Vite 前端热重载服务器（HMR，端口 `8080`）以及 Tauri 原生窗口。当修改 `src/` 下的前端代码或 `src-tauri/` 下的 Rust 代码时，将自动触发实时热重载或重新编译。

### 2.3 仅启动纯前端 Web 调试
```bash
npm run dev
```
- 本地访问：`http://localhost:8080/`
- 前端 `api/tauri.ts` 内置了 IPC Mock 适配层（`mock.ts`），可在纯标准浏览器环境中进行样式调优、格式工具条调试与组件布局测试。

---

## 3. 测试与质量检查

Zen Sticky 维持着严格的代码质量与测试标准，包含 **Vitest 前端单元测试** 与 **Cargo Rust 后端单元测试**。

### 3.1 前端单元测试 (Vitest)
```bash
# 执行全量前端单测
npm run test

# 启动单测监听模式
npm run test:watch
```
- **测试覆盖范围**：
  - ✅ `markup.test.ts`：富文本行内标记解析（粗体、斜体、下划线、波浪线、高亮、删除线、实体转义与特殊符号嵌套）；
  - ✅ `blockformat.test.ts`：光标选区富文本快捷包裹与切换算法；
  - ✅ `localdate.test.ts`：本地时区日期计算、格式转换与补零逻辑；
  - ✅ `debounce.test.ts`：防抖计时器与立即触发取消逻辑；
  - ✅ `mock.test.ts`：浏览器环境 IPC 响应契约模拟。

### 3.2 Rust 后端单元测试 (Cargo Test)
```bash
cd src-tauri
cargo test
```
- **139+ 项严格单测覆盖**：
  - ✅ **密码学安全性 (`crypto.rs`)**：Argon2id 密钥派生、XChaCha20-Poly1305 加解密一致性、防篡改拦截、错误 PIN 拦截、会话密钥 `SessionKey` 缓存再加密校验；
  - ✅ **防爆破限速门 (`commands.rs`)**：`UnlockGate` 冷却时间递增与解封断言；
  - ✅ **两代轮转备份与容灾恢复 (`storage.rs`)**：有效主文件轮转两代、损坏文件拒绝污染备份、两代降级恢复与告警级别生成；
  - ✅ **Schema 迁移向下兼容 (`migrate.rs`)**：v1/v2 历史数据升级到 v3、相对日期推算、HTML 标签转 Markdown、UUID 规范化；
  - ✅ **数据脱敏与 IPC 隔离 (`models.rs`)**：`for_ipc()` 密文信封剥离、`sanitized_for_disk()` 会话 PIN 与明文物理清零；
  - ✅ **时间轴分类算法 (`datetime.rs`)**：跨月网格对齐、预设推算、时间分桶与多维度周期过滤。

### 3.3 代码规范与格式化 (ESLint / Prettier / Rustfmt)
```bash
# 前端代码检查与自动修复
npm run lint
npm run lint:fix

# 前端代码格式化检查与自动排版
npm run format:check
npm run format

# Rust 代码格式化与规范检查
cd src-tauri
cargo fmt --check
cargo clippy
```

---

## 4. 生产构建与发布打包

### 4.1 执行一键生产构建
```bash
npm run tauri build
```

### 4.2 编译优化策略 (`Cargo.toml`)
为了实现极致的超轻量可执行文件体积与最高运行性能，发布配置启用了全量优化：

```toml
[profile.release]
opt-level = 3        # 最大程度优化速度与代码尺寸
lto = true           # 启用全程序跨模块链接时优化 (Link-Time Optimization)
codegen-units = 1    # 减少并行单元以实现最佳 LTO 效果
panic = "abort"      # 发生 panic 时直接终止，消除展开堆栈开销
strip = true         # 剔除所有调试符号与符号表
```

### 4.3 构建产物路径
- **可执行文件**：`src-tauri/target/release/zen-sticky.exe` (Windows)
- **安装包 (Bundle)**：若开启 bundle，安装包将生成在 `src-tauri/target/release/bundle/` 目录下。

---

## 5. 调试与开发者工具箱 (Developer Toolbox)

在应用运行期间，Zen Sticky 在系统托盘中内置了开箱即用的开发者调试菜单：

1. 右键点击系统右下角托盘图标，勾选 **“🛠️ 启用调试菜单”**；
2. 菜单中将实时解锁以下调试指令：
   - 🔍 **打开 DevTools 调试控制台**：呼出 Chromium 开发者工具，检查 DOM 树、控制台日志与网络事件；
   - 🔄 **强制重载前端页面 (Reload)**：不重启 Rust 后端的情况下快速刷新 Web 视图；
   - 📁 **打开数据存储目录 (Explorer)**：一键在资源管理器中定位 `%APPDATA%\ZenSticky\` 查看 `zen_data.json` 与 `.bak` 文件；
   - 🌱 **重置为初始数据**：一键恢复至初始种子便签（支持 Ctrl+Z 撤销）；
   - 🪟 **复位窗口位置与尺寸**：将便签窗口强制复位为标准 328x440 像素并居中于主显示器屏幕。

---

## 6. 常见问题与排查 (Troubleshooting)

### Q1: 为什么启动端口是 8080？
- **说明**：在 `vite.config.ts` 中配置了 `server: { port: 8080, strictPort: true }`，确保 Tauri 在启动时能稳定连接到固定端口的前端服务。

### Q2: 修改私密便签后，打开 `zen_data.json` 为什么看不到明文？
- **说明**：这是核心安全设计。所有私密便签均采用 `SecretBox` AEAD 认证加密，落盘时明文字段会被强制剥离，明文绝不以非加密形式写入硬盘。

### Q3: 为什么关闭窗口后程序没有退出？
- **说明**：Zen Sticky 作为桌面常驻便签，点击右上角 ✕ 按钮或 Alt+F4 时默认执行 `window.hide()` 隐藏至系统托盘。如需彻底退出，请在托盘右键选择退出或通过快捷键操作。
