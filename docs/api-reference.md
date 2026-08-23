# Tauri IPC 指令与 API 参考手册 (API Reference)

本文档系统性地列出 **Zen Sticky** 前后端之间定义的全部 53 个 Tauri IPC（进程间通信）指令及数据模型。前端通过 `src/api/tauri.ts` 进行了强类型 Promise 封装，底层由 Rust 端 `src-tauri/src/commands.rs` 统一处理并与 `actions.rs`、`crypto.rs`、`storage.rs` 交互。

---

## 1. 基础数据与系统状态接口

### 1.1 `get_initial_data`
- **Rust 指令**：`commands::get_initial_data`
- **前端封装**：`api.getInitialData()`
- **参数**：无
- **返回值**：`InitPayload`
  ```typescript
  interface InitPayload {
    state: AppState;
    palettes: PaletteDef[];
    now_iso: string; // 格式："YYYY-MM-DDTHH:mm"
    warning: string | null; // 加载期告警（如数据损坏已从备份恢复、两代备份失效已重置等），仅首次调用返回
  }
  ```
- **说明**：获取应用程序启动所需的全部初始状态，包含全量便签数据、7 套主题调色板定义、当前系统本地 ISO 时间及数据加载告警信息。

### 1.2 `take_save_error`
- **Rust 指令**：`commands::take_save_error`
- **前端封装**：`drainSaveError()` (在每次 IPC 成功后自动执行)
- **参数**：无
- **返回值**：`string | null`
- **说明**：采用 `take` 语义取出并清空最近一次磁盘写入失败的错误信息。若磁盘满、无权限或文件被占用，前端通过 `onSaveFailure` 钩子立刻弹出告警通知，杜绝数据落盘失败被静默吞掉。

---

## 2. 窗口控制、托盘与几何布局接口

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `toggle_pin` | `api.togglePin()` | 无 | `boolean` | 切换便签窗口的“总在最前”（置顶）状态，返回切换后的布尔值 |
| `minimize_window` | `api.minimizeWindow()` | 无 | `void` | 最小化当前便签窗口 |
| `close_window` | `api.closeWindow()` | 无 | `void` | 隐藏当前窗口至系统托盘常驻，防止误触关闭退出进程 |
| `exit_app` | `api.exitApp()` | 无 | `void` | 保存当前窗口几何坐标并彻底终止程序进程 |
| `start_dragging` | `api.startDragging()` | 无 | `void` | 通知 Tauri 原生窗口启动拖动（用于无边框顶栏/底栏拖拽） |
| `save_window_geometry` | `api.saveWindowGeometry()` | 无 | `void` | 显式将当前窗口的真实屏幕坐标 `(x, y)` 与尺寸 `(width, height)` 原子落盘 |
| `get_window_dock_info` | `api.getWindowDockInfo()` | 无 | `DockInfo` | 计算当前窗口与屏幕左右边缘的吸附距离（阈值 65px）与停靠侧边 |
| `set_window_dock_state` | `api.setWindowDockState(side, state, tabWidth?)` | `side: DockSide, state: DockState, tabWidth?: number` | `void` | 切换屏幕边缘停靠态（`expanded` 展开 / `collapsed` 折叠为仅露出书签条） |

### 窗口停靠数据模型：
```typescript
type DockSide = 'none' | 'right' | 'left';
type DockState = 'expanded' | 'collapsed';

interface DockInfo {
  side: DockSide;
  is_near_edge: boolean;
  screen_width: number;
  screen_height: number;
  window_x: number;
  window_y: number;
  window_width: number;
  window_height: number;
}
```

---

## 3. 分类与书签管理接口

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `set_active_category` | `api.setActiveCategory(index)` | `index: number` | `AppState` | 切换当前选中的便签书签页；若离开私密便签则自动触发内存上锁 |
| `create_category` | `api.createCategory(kind)` | `kind: string` | `AppState` | 新建便签分类（`"todo"`, `"timeline"`, `"normal"`, `"secret"`） |
| `delete_category` | `api.deleteCategory(index)` | `index: number` | `AppState` | 删除指定索引分类，若删除后列表为空自动补入初始分类，并清理对应会话密钥 |
| `rename_category` | `api.renameCategory(index, name)` | `index: number, name: string` | `AppState` | 对指定索引的便签分类重命名 |
| `move_category` | `api.moveCategory(index, delta)` | `index: number, delta: number` | `AppState` | 调整书签列表中分类的排列顺序（-1 前移，1 后移） |
| `next_theme` | `api.nextTheme()` | 无 | `AppState` | 循环切换当前激活分类的下一个调色板配色 |
| `set_theme` | `api.setTheme(themeIndex)` | `themeIndex: number` | `AppState` | 直接指定当前激活分类的调色板索引（0~6） |
| `set_category_theme` | `api.setCategoryTheme(index, themeIndex)` | `index: number, themeIndex: number` | `AppState` | 为指定索引的分类修改调色板配色 |
| `toggle_timeline_tab` | `api.toggleTimelineTab()` | 无 | `AppState` | 切换日程时间轴标签的显示/隐藏状态 |
| `toggle_secret_tab` | `api.toggleSecretTab()` | 无 | `AppState` | 切换私密便签标签的显示/隐藏状态（隐藏时自动上锁并擦除会话密钥） |

---

## 4. 待办清单接口 (Todo Operations)

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `add_todo` | `api.addTodo(text)` | `text: string` | `AppState` | 在当前待办分类中追加一项任务，默认截止时间设为今日 18:00 |
| `toggle_todo` | `api.toggleTodo(id)` | `id: string` | `AppState` | 切换待办完成状态；若标记为完成，同步将其下所有子任务标记为完成 |
| `delete_todo` | `api.deleteTodo(id)` | `id: string` | `AppState` | 根据事项 ID 删除待办任务 |
| `update_todo_text` | `api.updateTodoText(id, text)` | `id: string, text: string` | `AppState` | 修改任务文本；连续输入在撤销栈中自动合并 |
| `set_todo_due` | `api.setTodoDue(id, due)` | `id: string, due: string \| null` | `AppState` | 设置或清除任务截止时间（ISO 格式如 `2026-08-23T18:00`） |
| `toggle_todo_pin` | `api.toggleTodoPin(id)` | `id: string` | `AppState` | 切换单个任务在待办列表中的置顶状态 |
| `move_todo` | `api.moveTodo(id, delta)` | `id: string, delta: number` | `AppState` | 步进调整任务顺序（-1 上移，1 下移） |
| `move_todo_to_category` | `api.moveTodoToCategory(todoId, targetCatId)` | `todoId: string, targetCatId: string` | `AppState` | 将待办事项跨分类迁移至目标待办分类 |
| `reorder_todo` | `api.reorderTodo(fromId, toId)` | `fromId: string, toId: string` | `AppState` | 将 `fromId` 任务拖拽插入至 `toId` 的位置 |
| `clear_completed` | `api.clearCompleted()` | 无 | `AppState` | 批量删除当前分类下所有已完成的待办事项 |
| `toggle_completed_collapsed` | `api.toggleCompletedCollapsed()` | 无 | `AppState` | 展开或折叠“已完成事项”区域 |

---

## 5. 多级子任务接口 (Subtasks)

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `add_subtask` | `api.addSubtask(id)` | `id: string` (父任务ID) | `AppState` | 为指定任务新增一条默认子任务，并自动展开子任务列表 |
| `toggle_subtask` | `api.toggleSubtask(id, subtaskId)` | `id: string, subtaskId: string` | `AppState` | 切换指定子任务的完成状态 |
| `delete_subtask` | `api.deleteSubtask(id, subtaskId)` | `id: string, subtaskId: string` | `AppState` | 删除指定子任务 |
| `update_subtask_text` | `api.updateSubtaskText(id, subtaskId, text)` | `id: string, subtaskId: string, text: string` | `AppState` | 更新子任务文本；若为空自动删除该子任务 |
| `toggle_subtasks_collapsed` | `api.toggleSubtasksCollapsed(id)` | `id: string` | `AppState` | 展开或收起指定任务下的子任务列表 |

---

## 6. 记事与私密加密便签接口

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `update_memo` | `api.updateMemo(catId, text)` | `catId: string, text: string` | `AppState` | 按分类 ID 防抖更新普通记事内容，连续打字合并撤销步数 |
| `unlock_secret` | `api.unlockSecret(pin)` | `pin: string` | `string` | 校验 PIN 并解密私密备忘。连续输错受 `UnlockGate` 冷却限速保护 |
| `get_secret_text` | `api.getSecretText()` | 无 | `string` | 获取已解锁会话中的私密明文（IPC 载荷隔离，仅在显式请求时过桥） |
| `set_secret_pin` | `api.setSecretPin(pin, text, oldPin?)` | `pin: string, text: string, oldPin?: string` | `AppState` | 首次设置或修改 PIN 码，需经过权限校验与密码强度验证 |
| `update_secret_memo` | `api.updateSecretMemo(catId, text)` | `catId: string, text: string` | `void` | 在已解锁状态下更新私密内容，复用内存会话密钥进行轻量再加密（`seal_with_session`） |
| `lock_secret` | `api.lockSecret()` | 无 | `AppState` | 立即锁定私密便签，执行 `zeroize` 内存清零并作废会话密钥 |

---

## 7. 日程时间轴与日期辅助接口

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `set_timeline_scope` | `api.setTimelineScope(scope)` | `scope: string` (`"all"` 或指定分类 ID) | `AppState` | 切换时间轴聚合的数据源分类范围 |
| `set_timeline_period` | `api.setTimelinePeriod(period)` | `period: string` (`"all"`, `"today"`, `"tomorrow"`, `"week"`, `"month"`) | `AppState` | 切换时间轴视图的日期过滤区间 |
| `add_timeline_item` | `api.addTimelineItem(catId, text, due)` | `catId: string, text: string, due: string \| null` | `AppState` | 在时间轴视图下直接快捷向目标待办分类创建带截止日期的事项 |
| `get_timeline_groups` | `api.getTimelineGroups()` | 无 | `TimelineGroup[]` | 由 Rust 后端统一计算时间轴分桶（已逾期、今天、明天、本周、未来等）并返回结构化数据 |
| `get_timeline_presets` | `api.getTimelinePresets()` | 无 | `Preset[]` | 获取时间轴常用快捷预设（包含动态计算的截止时间与颜色） |
| `get_picker_presets` | `api.getPickerPresets()` | 无 | `Preset[]` | 获取日期时间弹窗的智能快捷预设（今天 18:00、明天 10:00、本周末等） |
| `get_month_grid` | `api.getMonthGrid(year, month)` | `year: number, month: number` | `DayCell[]` | 计算并生成 42 格对齐的月历网格数据（带补齐前后月、今日、周末标记） |

### 时间轴数据结构：
```typescript
interface TimelineRow {
  id: string;
  cat_id: string;
  cat_name: string;
  text: string;
  due_at: string | null;
  due_label: string;
  completed: boolean;
  is_overdue: boolean;
}

interface TimelineGroup {
  id: string;
  title: string;
  rows: TimelineRow[];
}
```

---

## 8. 撤销、重置与备份恢复接口

| 指令名称 | 前端 API 方法 | 参数签名 | 返回值 | 业务说明 |
| :--- | :--- | :--- | :--- | :--- |
| `undo` | `api.undo()` | 无 | `AppState` | 从脱敏历史快照栈中弹出上一次状态并恢复（支持最多 30 步撤销） |
| `reset_to_seed` | `api.resetToSeed()` | 无 | `AppState` | 将全部便签重置为初始种子示例数据（操作进入撤销栈可回退） |
| `export_backup` | `api.exportBackup(includeSecrets)` | `includeSecrets: boolean` | `string` | 弹出系统保存对话框导出备份 JSON 文件；默认不带私密密文以防离线字典攻击 |
| `import_backup` | `api.importBackup(content)` | `content: string` | `AppState` | 校验并解析备份 JSON，自动执行多版本无损迁移并原子覆盖本地存储 |

---

## 9. 前后端核心类型契约 (`src/types/index.ts`)

```typescript
export type CategoryType = 'todo' | 'timeline' | 'normal' | 'secret';

export interface Category {
  id: string;
  cat_type: CategoryType;
  name: string;
  theme_index: number;
  is_hidden?: boolean;
  todo_items: TodoItem[];
  is_completed_collapsed: boolean;
  memo_text: string;
  memo_image_path: string;
  timeline_scope: string;
  timeline_period: string;
  pin_is_set: boolean; // 是否已设过 PIN（密文信封不进入 IPC 载荷）
  is_unlocked: boolean; // 本次会话是否已解锁（由后端派生下发）
}

export interface AppState {
  schema_version: number;
  categories: Category[];
  active_index: number;
  is_pinned: boolean;
  window_geometry?: Geometry;
}
```
