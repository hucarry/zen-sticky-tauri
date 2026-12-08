# 开发、构建与测试指南 (Development Guide)

## 1. 环境准备

- **Rust Toolchain**: `stable`（2021 edition），附带 `rustfmt` 与 `clippy` 组件
- **Windows 编译工具链**: Visual Studio C++ Build Tools（MSVC x64）

---

## 2. 常用命令

```powershell
# 运行开发模式（带控制台日志与性能打点）
cargo run -p zen-sticky

# 格式与静态检查（警告即失败）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# 运行全工作区单元测试（zen-core + zen-sticky）
cargo test --workspace

# 构建单文件绿色版 Release（静态 CRT + LTO）
cargo build -p zen-sticky --release
```

产物位于 `target/release/zen-sticky.exe`。

---

## 3. 调试工具

在 Debug 模式下运行 `zen-sticky` 时，右键系统托盘默认开启 **🛠️ 开发者调试工具**：
- 📁 打开数据存储目录（`%APPDATA%\ZenSticky`）
- 🌱 重置为初始数据（弹出确认框，支持 `Ctrl+Z` 撤销）
- 🪟 复位窗口位置与尺寸（328 × 440 居中）
- 📄 控制台打印当前脱敏后的 State JSON
