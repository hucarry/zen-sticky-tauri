# 数据存储、原子写入与版本迁移规范 (Data Storage & Migration)

本文档深入阐述 **Zen Sticky** 的本地存储方案、持久化路径规范、防损坏原子写入机制、灾难备份与跨版本向下兼容迁移策略。

---

## 1. 存储路径与规范

Zen Sticky 所有本地持久化文件统一托管在操作系统的标准应用程序数据目录下，杜绝任意散落：

- **数据根目录**：
  - Windows: `%APPDATA%\ZenSticky\` (例如 `C:\Users\<Username>\AppData\Roaming\ZenSticky\`)
  - macOS: `~/Library/Application Support/ZenSticky/`
  - Linux: `~/.local/share/ZenSticky/`
- **核心文件分布**：
  - `zen_data.json`：主数据存储文件（格式化 JSON，当前 Schema v3）。
  - `zen_data.json.bak`：上一版本的安全备份副本。
  - `zen_data.json.<pid>.tmp`：带进程号的临时写入文件，用于原子重命名（Atomic Rename），避免多实例互相覆盖。
  - `images/`：便签图片/截图存储专用子目录。

---

## 2. 防损坏的“双保险”原子写入模型

为防止操作系统突发断电、进程强退导致数据写入不全或 JSON 文件损坏，`storage.rs` 实现了严密的原子化落盘流程：

```mermaid
sequenceDiagram
    autonumber
    participant App as 业务层 (AppState)
    participant Sanitize as 数据脱敏 (sanitized_for_disk)
    participant Temp as zen_data.json.tmp
    participant Main as zen_data.json (主数据)
    participant Bak as zen_data.json.bak (安全备份)

    App->>Sanitize: 过滤内存中的解密明文与 PIN 码
    Sanitize->>Temp: 1. 写入格式化 JSON 到临时文件
    Temp->>Temp: 2. 强制 flush 刷盘
    Main->>Bak: 3. 若原主文件存在且有效，复制为备份文件 .bak
    Temp->>Main: 4. 原子重命名覆盖主文件 (Rename)
    Note over Main: 完成安全写入，杜绝产生 0 字节半写入坏文件
```

### 容灾恢复策略 (`recover_or_seed`)：
1. **优先读取**：尝试加载 `zen_data.json`；
2. **格式校验**：若解析失败（如 JSON 语法损坏），系统将自动尝试加载 `zen_data.json.bak` 进行无缝降级恢复；
3. **安全兜底**：若备份亦不存在或损坏，自动生成一套内含示例待办、时间轴和使用教程的种子初始数据（Seed Data），并弹窗向用户发出告警提示，确保客户端绝对不会崩溃。

---

## 3. Schema 数据模型规范 (v3)

### 3.1 完整数据结构 (JSON Schema)

```json
{
  "schema_version": 3,
  "categories": [
    {
      "id": "cat-8a12f9b0",
      "cat_type": "todo",
      "name": "待办清单",
      "theme_index": 4,
      "is_completed_collapsed": false,
      "memo_text": "",
      "memo_image_path": "",
      "timeline_scope": "all",
      "timeline_period": "all",
      "secret": null,
      "todo_items": [
        {
          "id": "td-91e84a21",
          "text": "完成项目架构文档编写",
          "due_at": "2026-08-21T18:00",
          "completed": false,
          "is_pinned": true,
          "subtasks": [
            {
              "id": "st-55f2b8a1",
              "text": "补充 IPC 指令参考",
              "completed": true
            },
            {
              "id": "st-61c3d902",
              "text": "补充数据迁移流程图",
              "completed": false
            }
          ],
          "subtasks_collapsed": false
        }
      ]
    },
    {
      "id": "cat-3b7401c9",
      "cat_type": "secret",
      "name": "私密备忘",
      "theme_index": 6,
      "is_completed_collapsed": false,
      "memo_text": "",
      "memo_image_path": "",
      "timeline_scope": "all",
      "timeline_period": "all",
      "secret": {
        "salt": "v7F3...B4=",
        "nonce": "kM91...Xp=",
        "ciphertext": "8s9A...=="
      },
      "todo_items": []
    }
  ],
  "active_index": 0,
  "is_pinned": false,
  "window_geometry": {
    "x": 200,
    "y": 150,
    "width": 328,
    "height": 440
  }
}
```

### 3.2 实体类型定义 (Rust & TypeScript 对齐)

| 实体 | 关键字段 | 类型 | 说明 |
| :--- | :--- | :--- | :--- |
| `AppState` | `schema_version` | `u32` | 当前数据结构版本号（当前为 3） |
| | `categories` | `Vec<Category>` | 分类列表 |
| | `active_index` | `usize` | 当前激活分类索引（越界自动 clamp） |
| | `is_pinned` | `bool` | 是否全局置顶 |
| `Category` | `id` | `String` | 唯一标识，格式为 `cat-xxxxxxxx` |
| | `cat_type` | `CategoryType` | 枚举：`todo`, `timeline`, `normal`, `secret` |
| | `name` | `String` | 分类展示名称 |
| | `theme_index` | `usize` | 对应调色板索引（0~6） |
| | `secret` | `Option<SecretBox>`| 加密信封（仅当类型为 secret 时有效） |
| `TodoItem` | `id` | `String` | 唯一标识，格式为 `td-xxxxxxxx` |
| | `due_at` | `Option<NaiveDateTime>` | 格式化时间 `YYYY-MM-DDTHH:mm` |
| | `is_pinned` | `bool` | 是否在当前待办列表中置顶 |
| | `subtasks` | `Vec<Subtask>` | 子任务嵌套数组 |
| `Subtask` | `id` | `String` | 唯一标识，格式为 `st-xxxxxxxx` |
| | `text` | `String` | 子任务描述内容 |
| | `completed` | `bool` | 完成状态 |

---

## 4. 渐进式多版本迁移体系 (`migrate.rs`)

为了支持原型期版本及未来历史版本用户的无缝平滑升级，系统内建了多版本升级管道：

```mermaid
flowchart LR
    RawJSON[原始 JSON 文本] --> Detect{版本探测与反序列化}
    Detect -->|schema_version == 3| Direct[直接加载 AppState v3]
    Detect -->|schema_version == 2| V2toV3[升级器: V2 -> V3\n补齐密文信封与时间轴类型]
    Detect -->|无版本号 / 旧原型| V1toV2[升级器: V1 -> V2\n文本日期转 ISO、生成 UUID]
    
    V1toV2 --> V2toV3
    V2toV3 --> Direct
    Direct --> Clamp[校验与索引边界收敛 clamp_active]
    Clamp --> MemoryState[载入内存 AppState]
```

### 迁移处理要点：
1. **相对时间转换**：原型版中的相对日期（如 `"today 18:00"`, `"明天 10:00"`, `"weekend"`）在升级时结合系统基准日期自动精确推算转换为标准 ISO 时间戳（`2026-08-21T18:00`）。
2. **ID 规范化**：旧版的数字累加 ID（如 `"1"`, `"2"`）自动升级为带前缀的高熵 UUID（如 `"cat-4f81c9a0"`），彻底消除合并或导入时的 ID 碰撞冲突。
3. **单例约束检查**：保证 `timeline` 与 `secret` 分类全局唯一，重复旧数据自动合并或规整。
