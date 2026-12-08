# Zen Sticky 技术与开发文档库

本目录收录了 **Zen Sticky**（纯 Rust + Slint 原生桌面便签）的架构、数据持久化、密码学安全体系、设计系统、性能测量以及开发测试指引。

---

## 📚 文档目录索引

```text
docs/
├── architecture.md                 # 🏛️ Cargo Workspace 架构、线程模型与平台集成
├── data-storage-and-migration.md   # 💾 两代轮转备份、原子写入与 Schema v3 迁移
├── security.md                     # 🔐 Argon2id + XChaCha20-Poly1305、冷却门与内存清零
├── ui-and-design-system.md         # 🎨 7 大调色板、贴边停靠、书签微交互与 Slint token
├── performance.md                  # ⚡ 原生版实测指标与打包体积
└── development-guide.md            # 🛠️ Workspace 开发、Clippy / Cargo Test 与打包指南
```
