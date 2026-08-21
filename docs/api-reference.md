# Tauri IPC 指令与 API 参考手册 (API Reference)

本文档列出 **Zen Sticky** 前后端之间定义的所有 Tauri IPC（进程间通信）接口。前端通过 `src/api/tauri.ts` 对指令进行了强类型包装，底层由 Rust 端 `src-tauri/src/commands.rs` 统一处理。

---

## 1. 基础数据与初始化接口

### 1.1 `get_initial_data`
- **说明**：获取应用程序启动所需的全部初始状态，包含便签数据、7 套主题调色板定义、当前系统 ISO 时间。
- **参数**：无
- **返回值**：`InitPayload`
  ```typescript
  interface InitPayload {
    state: AppState;
    palettes: PaletteDef[];
    now_iso: string; // 格式："YYYY-MM-DDTHH:mm"
  }
  ```

---

## 2. 窗口控制与全局操作

| 指令名称 | 参数 | 返回值 | 说明 |
| :--- | :--- | :--- | :--- |
| `toggle_pin` | 无 | `boolean` | 切换便签窗口的“总在最前”（置顶）状态，返回切换后的布尔值 |
| `undo` | 无 | `AppState` | 从历史快照栈中弹出上一次状态并恢复（支持最多 30 步撤销） |
| `start_dragging` | 无 | `void` | 通知 Tauri 原生窗口启动拖动（用于自定义标题栏/底栏） |
| `minimize_window` | 无 | `void` | 最小化当前便签窗口 |
| `close_window` | 无 | `void` | 安全退出并关闭应用程序 |

---

## 3. 分类与书签管理接口

### 3.1 `set_active_category`
- **参数**：`index: number`
- **返回值**：`AppState`
- **说明**：切换当前选中的便签书签页。

### 3.2 `create_category`
- **参数**：`kind: string`（可选值：`"todo"`, `"timeline"`, `"normal"`, `"secret"`）
- **返回值**：`AppState`
- **说明**：新建指定类型的便签分类（其中 `timeline` 和 `secret` 遵循单例约束，若已存在则直接跳转激活）。

### 3.3 `delete_category`
- **参数**：`index: number`
- **返回值**：`AppState`
- **说明**：删除指定索引的分类，若删除后列表为空，会自动补入默认的初始分类。

### 3.4 `rename_category`
- **参数**：`index: number`, `name: string`
- **返回值**：`AppState`
- **说明**：对指定索引的便签分类重命名。

### 3.5 `move_category`
- **参数**：`index: number`, `delta: number`（-1 表示上移/前移，1 表示下移/后移）
- **返回值**：`AppState`
- **说明**：调整书签列表中分类的排列顺序。

### 3.6 主题切换
- `next_theme()` -> `AppState`：循环切换当前激活分类的下一个调色板配色。
- `set_theme(theme_index: number)` -> `AppState`：直接指定当前激活分类的调色板索引（0~6）。

---

## 4. 待办清单接口 (Todo Operations)

| 指令名称 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- |
| `add_todo` | `text: string` | `AppState` | 在当前待办分类中追加一项任务，默认截止时间设为今日 18:00 |
| `toggle_todo` | `id: string` | `AppState` | 切换待办完成状态；若标记为完成，会同步将其下所有子任务标记为完成 |
| `delete_todo` | `id: string` | `AppState` | 根据事项 ID 删除待办任务 |
| `update_todo_text`| `id: string, text: string` | `AppState` | 修改任务文本；若文本修剪后为空，则触发自动删除 |
| `set_todo_due` | `id: string, due: string \| null` | `AppState` | 设置或清除任务截止时间（ISO 字符串如 `2026-08-21T18:00`） |
| `toggle_todo_pin` | `id: string` | `AppState` | 切换单个任务在列表中的置顶状态 |
| `move_todo` | `id: string, delta: number` | `AppState` | 步进调整任务顺序（-1 上移，1 下移） |
| `reorder_todo` | `from_id: string, to_id: string` | `AppState` | 将 `from_id` 任务拖拽插入至 `to_id` 的位置 |
| `clear_completed`| 无 | `AppState` | 批量删除当前分类下所有已完成的待办事项 |
| `toggle_completed_collapsed` | 无 | `AppState` | 展开或折叠“已完成事项”区域 |

---

## 5. 多级子任务接口 (Subtasks)

| 指令名称 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- |
| `add_subtask` | `id: string` (父任务ID) | `AppState` | 为指定任务新增一条默认子任务，并自动展开子任务列表 |
| `toggle_subtask` | `id: string, subtask_id: string` | `AppState` | 切换指定子任务的完成状态 |
| `delete_subtask` | `id: string, subtask_id: string` | `AppState` | 删除指定子任务 |
| `update_subtask_text` | `id: string, subtask_id: string, text: string` | `AppState` | 更新子任务文本；若为空自动删除该子任务 |
| `toggle_subtasks_collapsed` | `id: string` | `AppState` | 展开或收起指定任务下的子任务列表 |

---

## 6. 记事与私密加密便签接口

### 6.1 `update_memo`
- **参数**：`text: string`
- **返回值**：`AppState`
- **说明**：更新普通记事分类的内容并自动持久化。

### 6.2 `unlock_secret`
- **参数**：`pin: string`
- **返回值**：`Promise<string>`
- **说明**：使用 PIN 码解密私密备忘信封。若 PIN 正确返回明文字符串；若错误则返回异常（`CryptoError::WrongPin`）。

### 6.3 `set_secret_pin`
- **参数**：`pin: string, text: string`
- **返回值**：`Promise<AppState>`
- **说明**：首次为私密便签设置 PIN 码或修改 PIN 码，并写入初始明文加密存储。

### 6.4 `update_secret_memo`
- **参数**：`text: string`
- **返回值**：`Promise<void>`
- **说明**：在已解锁状态下更新私密内容，Rust 后端使用原 Salt 和新 Nonce 进行安全再加密（`reseal`）。

### 6.5 `lock_secret`
- **参数**：无
- **返回值**：`AppState`
- **说明**：立即锁定私密便签，清空内存中的解密文本和会话 PIN，并执行 `zeroize` 内存擦除。

---

## 7. 日程时间轴与日期辅助接口

### 7.1 `set_timeline_period`
- **参数**：`period: string`（可选值：`"all"`, `"today"`, `"tomorrow"`, `"week"`, `"month"`）
- **返回值**：`AppState`
- **说明**：切换时间轴视图的日期过滤区间。

### 7.2 `add_timeline_item`
- **参数**：`cat_id: string, text: string, due: string | null`
- **返回值**：`AppState`
- **说明**：在时间轴视图下直接快捷向目标待办分类创建带截止日期的事项。

### 7.3 `get_timeline_presets` & `get_picker_presets`
- **参数**：无
- **返回值**：`Preset[]`
  ```typescript
  interface Preset {
    label: string; // 如 "今天 18:00"、"明天 10:00"、"本周末"
    due: string | null;
    color: string;
  }
  ```

### 7.4 `get_month_grid`
- **参数**：`year: number, month: number` (月份 1~12)
- **返回值**：`DayCell[]`
- **说明**：计算并生成日历选择器网格（包含补齐的前后月日期、是否为今日、周末标记）。

---

## 8. 数据导入导出与备份接口

### 8.1 `export_backup`
- **参数**：无
- **返回值**：`Promise<string>`
- **说明**：弹出系统保存对话框（通过 `rfd` 原生文件选择器），导出无密文泄漏的完整格式化备份 JSON 文件，成功返回目标文件路径。

### 8.2 `import_backup`
- **参数**：`content: string` (JSON 字符串)
- **返回值**：`Promise<AppState>`
- **说明**：校验并解析备份 JSON，自动执行向下兼容迁移并覆盖写入本地持久化，返回导入后的全新状态。
