# 数据存储、原子写入与版本迁移规范 (Data Storage & Migration)

本文档深入阐述 **Zen Sticky** 的本地存储方案、持久化路径规范、防损坏原子写入机制、两代轮转灾难备份与跨版本向下兼容迁移策略。

---

## 1. 存储路径与规范

Zen Sticky 所有本地持久化文件统一托管在操作系统的标准应用程序数据目录下，杜绝任意散落：

- **数据根目录**：
  - Windows: `%APPDATA%\ZenSticky\` (例如 `C:\Users\<Username>\AppData\Roaming\ZenSticky\`)
  - macOS: `~/Library/Application Support/ZenSticky/`
  - Linux: `~/.local/share/ZenSticky/`
- **核心文件分布**：
  - `zen_data.json`：主数据存储文件（格式化 JSON，当前 Schema v3）。
  - `zen_data.json.bak`：最近一代（第 0 代）有效数据的安全备份副本。
  - `zen_data.json.bak.1`：上一代（第 1 代）安全备份副本，形成两代备份梯队。
  - `zen_data.json.<pid>.tmp`：带进程 ID（PID）后缀的临时写入文件，避免多实例并行运行时互相冲突踩踏。
  - `images/`：便签图片/截图存储专用子目录。

---

## 2. 防损坏的两代轮转与原子写入模型

为防止突发断电、系统死机或进程强退导致数据写入不全或损坏，`storage.rs` 实现了严密的两代备份轮转与原子覆盖流程：

```mermaid
sequenceDiagram
    autonumber
    participant App as 业务层 (AppState)
    participant Sanitize as 数据脱敏 (sanitized_for_disk)
    participant Temp as zen_data.json.<pid>.tmp
    participant Main as zen_data.json (主数据)
    participant Bak0 as zen_data.json.bak (第0代备份)
    participant Bak1 as zen_data.json.bak.1 (第1代备份)

    App->>Sanitize: 1. 强制脱敏（擦除会话明文与明文 PIN）
    Sanitize->>Temp: 2. 写入格式化 JSON 并强制 sync_all 刷盘
    Main->>Main: 3. 校验现有主文件是否可正常解析 (is_recoverable)
    alt 主文件校验通过且可正常加载
        Bak0->>Bak1: 4a. 将原第 0 代备份推移覆盖为第 1 代备份 (.bak.1)
        Main->>Bak0: 4b. 将当前主文件复制为新第 0 代备份 (.bak)
    else 主文件已损坏或无法解析
        Note over Main,Bak0: 拒绝轮转！严禁将损坏文件推入备份，保护历史良好副本
    end
    Temp->>Main: 5. 原子重命名覆盖主文件 (Rename)
    Note over Main: 完成原子更新，彻底消除 0 字节半写入坏文件风险
```

### 2.1 严格轮转守卫 (`is_recoverable`)
在执行备份轮转前，系统会调用 `migrate::load_any` 进行反序列化和分类非空校验。
- **为何禁止仅做合法 JSON 校验**：`{"schema_version":99}` 或空分类文件也是合法 JSON，但会导致程序无法加载。若无条件轮转，两次保存就会将两代备份全部污染为无效数据。因此轮转判据与恢复判据保持绝对一致。

### 2.2 多层容灾恢复策略 (`recover_or_seed`)
当应用启动或加载主文件失败时，按如下优先级梯队自动恢复：
1. **优先读取主数据**：尝试解析 `zen_data.json`；
2. **第一代备份回退 (`Recovery::FromBackup(0)`)**：若主文件损坏，尝试加载 `zen_data.json.bak`；
3. **第二代备份回退 (`Recovery::FromBackup(1)`)**：若第一代备份亦损坏，自动降级尝试 `zen_data.json.bak.1`；
4. **种子数据兜底 (`Recovery::Seeded`)**：若两代备份均无法加载，自动生成包含待办清单、时间轴教程的默认种子数据。
5. **非静默告警**：无论命中哪一级回退，系统均会将具体恢复级别（如“数据损坏，已从上一代备份恢复”）封装在启动载荷的 `warning` 字段并弹窗提示用户，绝不静默掩盖异常。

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
      "is_hidden": false,
      "is_completed_collapsed": false,
      "memo_text": "",
      "memo_image_path": "",
      "timeline_scope": "all",
      "timeline_period": "all",
      "secret": null,
      "todo_items": [
        {
          "id": "td-91e84a21",
          "text": "**完成**项目架构文档编写",
          "due_at": "2026-08-23T18:00",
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
      "is_hidden": false,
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
| `AppState` | `schema_version` | `u32` | 当前数据结构版本号（当前固定为 3） |
| | `categories` | `Vec<Category>` | 分类列表 |
| | `active_index` | `usize` | 当前激活分类索引（越界或停在隐藏分类时自动 clamp） |
| | `is_pinned` | `bool` | 窗口是否全局置顶 |
| | `window_geometry` | `Option<Geometry>` | 窗口物理坐标 `(x, y)` 与尺寸 `(width, height)` |
| `Category` | `id` | `String` | 唯一标识，格式为 `cat-xxxxxxxx` |
| | `cat_type` | `CategoryType` | 枚举：`todo`, `timeline`, `normal`, `secret` |
| | `name` | `String` | 分类展示名称 |
| | `theme_index` | `usize` | 对应调色板索引（0~6） |
| | `is_hidden` | `bool` | 是否在书签侧栏中隐藏（仅时间轴和私密标签支持隐藏） |
| | `timeline_scope` | `String` | 时间轴聚合范围（`"all"` 或指定分类 ID） |
| | `timeline_period`| `String` | 时间轴日期过滤（`"all"`, `"today"`, `"tomorrow"`, `"week"`, `"month"`） |
| | `secret` | `Option<SecretBox>`| 加密信封（仅在落盘及导出勾选私密时存在，IPC 传输时剥离） |
| `TodoItem` | `id` | `String` | 唯一标识，格式为 `td-xxxxxxxx` |
| | `text` | `String` | 待办文本（支持 Markdown 富文本语法） |
| | `due_at` | `Option<NaiveDateTime>` | 格式化时间 `YYYY-MM-DDTHH:mm` |
| | `is_pinned` | `bool` | 是否在当前待办列表中置顶 |
| | `subtasks` | `Vec<Subtask>` | 子任务嵌套数组 |
| `Subtask` | `id` | `String` | 唯一标识，格式为 `st-xxxxxxxx` |
| | `text` | `String` | 子任务描述内容 |
| | `completed` | `bool` | 完成状态 |

---

## 4. 渐进式多版本迁移体系 (`migrate.rs`)

为了支持历史版本用户平滑升级，系统内建了完整的版本迁移管道：

```mermaid
flowchart LR
    RawJSON[原始 JSON 文本] --> Detect{版本探测与反序列化}
    Detect -->|schema_version == 3| Direct[直接反序列化 AppState v3]
    Detect -->|schema_version == 2| V2toV3[升级器: V2 -> V3\n补齐密文信封、时间轴与几何配置]
    Detect -->|无版本号 / 旧版原型| V1toV2[升级器: V1 -> V2\n文本相对日期转 ISO、生成 UUID、清理图标前缀]
    
    V1toV2 --> V2toV3
    V2toV3 --> Direct
    Direct --> Clamp[边界收敛与隐藏分类修正 clamp_active]
    Clamp --> MemoryState[载入内存 AppState]
```

### 迁移处理要点：
1. **相对时间转换**：原型版中的相对日期（如 `"today 18:00"`, `"明天 10:00"`, `"weekend"`）在升级时结合系统基准日期自动精确推算转换为标准 ISO 时间戳（`2026-08-23T18:00`）。
2. **ID 规范化**：旧版的数字累加 ID（如 `"1"`, `"2"`）自动升级为带前缀的高熵 UUID（如 `"cat-4f81c9a0"`），彻底消除合并或导入时的 ID 碰撞冲突。
3. **单例约束检查**：保证 `timeline` 与 `secret` 分类全局唯一，多余重复项自动降级为普通待办或记事分类。
4. **HTML 转 Markdown**：兼容老版本富文本 HTML 标签（如 `<b>`, `<i>`, `<u>`, `<strike>`, `<ol>`, `<ul>`），自动解析并转为新版 Markdown 语法。
