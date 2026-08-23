# Zen Sticky 官方技术与开发文档库

欢迎查阅 **Zen Sticky (极简桌面便签)** 的官方开发与技术文档库。本目录收录了关于项目架构、API 规范、数据持久化、密码学安全体系、前端设计系统以及开发测试规范的全方位指引。

---

## 📚 文档目录索引

```
docs/
├── architecture.md             # 🏛️ 系统架构、分层设计、托盘驻留与窗口停靠
├── api-reference.md            # 🔌 53 个 Tauri IPC 指令与 TypeScript 类型参考
├── data-storage-and-migration.md# 💾 两代轮转备份、原子写入与 Schema v3 迁移
├── security.md                 # 🔐 Argon2id + XChaCha20-Poly1305、冷却门与内存清零
├── ui-and-design-system.md     # 🎨 7 大调色板、贴边折叠收起、富文本工具条与微交互
└── development-guide.md        # 🛠️ 本地运行 (8080)、Vitest / Cargo 双端测试与调试工具箱
```

---

## 🧭 快速指引

- **想要了解整体架构、模块分层、窗口停靠与通信拓扑？**  
  👉 请阅读 [系统架构设计 (`architecture.md`)](./architecture.md)

- **需要查阅或扩展 Tauri IPC 指令与 TypeScript API？**  
  👉 请查阅 [API 参考手册 (`api-reference.md`)](./api-reference.md)

- **想知道数据是如何在本地两代轮转备份、原子落盘与平滑迁移的？**  
  👉 请查阅 [数据存储与版本迁移 (`data-storage-and-migration.md`)](./data-storage-and-migration.md)

- **关心私密便签的端到端加密、防暴力破解冷却门与内存清零？**  
  👉 请阅读 [安全与密码学设计 (`security.md`)](./security.md)

- **需要调整主题配色、屏幕边缘收起、富文本工具条或书签微交互？**  
  👉 请阅读 [UI 设计系统与交互规范 (`ui-and-design-system.md`)](./ui-and-design-system.md)

- **准备在本地配置环境、运行调试、运行双端单测 (Vitest / Cargo) 或打包发布？**  
  👉 请查阅 [开发与构建指南 (`development-guide.md`)](./development-guide.md)
