# Zen Sticky 官方技术与开发文档库

欢迎查阅 **Zen Sticky (极简桌面便签)** 的官方开发与技术文档库。本目录收录了关于项目架构、API 规范、数据持久化、安全体系以及前端设计的全方位指引。

---

## 📚 文档目录索引

```
docs/
├── architecture.md             # 🏛️ 系统架构与技术方案设计
├── api-reference.md            # 🔌 Tauri IPC 指令与 API 参考手册
├── data-storage-and-migration.md# 💾 数据存储、原子写入与版本迁移规范
├── security.md                 # 🔐 密码学与私密便签安全设计规范
├── ui-and-design-system.md     # 🎨 UI 设计系统、调色板与交互规范
└── development-guide.md        # 🛠️ 开发、构建与测试指南
```

---

## 🧭 快速指引

- **想要了解整体架构与前后端通信机制？**
  👉 请阅读 [系统架构设计 (`architecture.md`)](./architecture.md)
- **需要查看或扩展 Tauri IPC 指令（Commands）？**
  👉 请查阅 [API 参考手册 (`api-reference.md`)](./api-reference.md)
- **想知道数据是如何在本地安全落盘与兼容老版本的？**
  👉 请查阅 [数据存储与版本迁移 (`data-storage-and-migration.md`)](./data-storage-and-migration.md)
- **关心私密便签的端到端加密与防暴力破解设计？**
  👉 请阅读 [安全与密码学设计 (`security.md`)](./security.md)
- **需要调整主题配色、窗口尺寸或书签微交互？**
  👉 请阅读 [UI 设计系统与交互规范 (`ui-and-design-system.md`)](./ui-and-design-system.md)
- **准备在本地配置环境、运行调试、运行测试或打包构建？**
  👉 请查阅 [开发与构建指南 (`development-guide.md`)](./development-guide.md)
