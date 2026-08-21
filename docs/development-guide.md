# 开发、构建与测试指南 (Development & Build Guide)

本文档为 **Zen Sticky** 的贡献者与二次开发者提供完整的环境准备、本地运行、单元测试、打包发布及常见问题排查指引。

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
此命令会同时启动 Vite 前端热重载服务器（HMR）以及 Tauri 原生窗口。当修改 `src/` 下的前端代码或 `src-tauri/` 下的 Rust 代码时，将自动触发实时热重载或重新编译。

### 2.3 仅启动纯前端 Web 调试
```bash
npm run dev
```
- 访问：`http://localhost:5173/`
- 前端 `api/tauri.ts` 内置了 IPC Mock 适配层，可在纯浏览器环境中进行样式调优与组件布局测试。

---

## 3. 测试与质量检查

### 3.1 前端类型校验与构建测试
```bash
npm run build
```
此命令会调用 `vue-tsc` 执行全面的 TypeScript 严格类型检查，并使用 Vite 生成生产预览包。

### 3.2 Rust 后端单元测试
项目在 `models.rs`、`crypto.rs`、`datetime.rs`、`markup.rs`、`migrate.rs`、`actions.rs` 中编写了完善的单元测试套件：

```bash
cd src-tauri
cargo test
```

测试覆盖范围：
- ✅ **密码学安全性**：Argon2id 密钥派生、XChaCha20Poly1305 加解密一致性、密文篡改拦截、错误 PIN 拦截。
- ✅ **日期与时间解析**：多格式 ISO 时间、历史相对时间转换（"today 18:00"、"weekend" 等）、跨月末计算。
- ✅ **Schema 迁移兼容**：v1/v2 历史数据升级到 v3 格式的无损验证。
- ✅ **内存清理 (Zeroize)**：私密数据锁定与落盘脱敏断言。
- ✅ **纯函数业务逻辑**：待办添加、子任务级联完成、分类重排与边界收敛。

---

## 4. 生产构建与发布打包

### 4.1 执行一键生产构建
```bash
npm run tauri build
```

### 4.2 编译优化策略 (`Cargo.toml`)
为了实现极致的超轻量可执行文件体积与最高性能，发布配置启用了全量编译优化：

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
- **安装包 (Bundle)**：若在 `tauri.conf.json` 中开启 bundle，产物将生成在 `src-tauri/target/release/bundle/`。

---

## 5. 常见问题与排查 (Troubleshooting)

### Q1: 执行 `npm run tauri dev` 提示 `link.exe not found` 或 C++ 编译器错误？
- **原因**：Windows 系统未安装 MSVC C++ 构建工具。
- **解决**：安装 Visual Studio Build Tools 并勾选“使用 C++ 的桌面开发”，重启命令行终端。

### Q2: VS Code 中 Git 源代码管理显示上万个修改（10K）？
- **原因**：之前编译生成的 `node_modules/` 或 `src-tauri/target/` 被 VS Code 缓存扫描。
- **解决**：确保根目录下存在标准的 `.gitignore`，然后在 VS Code 中按 `Ctrl + Shift + P` 执行 `Git: Refresh` 刷新缓存。

### Q3: 为什么修改私密便签后，直接打开 `zen_data.json` 看不到明文？
- **说明**：这是预期内的安全设计。所有私密便签均采用 `SecretBox` 认证加密，落盘时明文字段会被强制剥离为 `None`，杜绝明文写入磁盘。
