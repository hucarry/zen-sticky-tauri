import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import type {
  AppState,
  InitPayload,
  Preset,
  DayCell,
  DockInfo,
  DockSide,
  DockState,
  TimelineGroup,
} from '../types';
import { mockInvoke } from './mock';

const DRAIN_CMD = 'take_save_error';
const IS_BROWSER_MOCK = typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window);

type SaveFailureReporter = (message: string) => void;

let reportSaveFailure: SaveFailureReporter | null = null;

/**
 * 注册"改动没落盘"的展示回调。
 *
 * 后端所有持久化失败都记在 take 语义的 save_error 里 —— 此前它们全是
 * `let _ = save_app_state(..)`，磁盘满 / 文件被占用 / 权限变更一律无声吞掉，内存状态
 * 照常返回，界面显示保存成功。这里在每条命令返回后取走一次，让用户当场知道界面上的
 * 内容此刻只存在于内存里。
 */
export function onSaveFailure(reporter: SaveFailureReporter): void {
  reportSaveFailure = reporter;
}

async function drainSaveError(): Promise<void> {
  if (!reportSaveFailure) return;
  try {
    const message = await tauriInvoke<string | null>(DRAIN_CMD);
    if (message) reportSaveFailure(message);
  } catch {
    // 取告警本身失败时不能再报一轮告警，否则会自我循环。
  }
}

const invoke = async <T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
  if (IS_BROWSER_MOCK) return mockInvoke<T>(cmd, args);
  try {
    const result = await tauriInvoke<T>(cmd, args);
    if (cmd !== DRAIN_CMD) void drainSaveError();
    return result;
  } catch (err) {
    console.error(`[IPC Error] ${cmd}:`, err);
    throw err;
  }
};

export const api = {
  getInitialData: () => invoke<InitPayload>('get_initial_data'),
  setActiveCategory: (index: number) => invoke<AppState>('set_active_category', { index }),
  nextTheme: () => invoke<AppState>('next_theme'),
  setTheme: (themeIndex: number) => invoke<AppState>('set_theme', { themeIndex }),
  setCategoryTheme: (index: number, themeIndex: number) =>
    invoke<AppState>('set_category_theme', { index, themeIndex }),
  togglePin: () => invoke<boolean>('toggle_pin'),
  addTodo: (text: string) => invoke<AppState>('add_todo', { text }),
  toggleTodo: (id: string) => invoke<AppState>('toggle_todo', { id }),
  deleteTodo: (id: string) => invoke<AppState>('delete_todo', { id }),
  updateTodoText: (id: string, text: string) => invoke<AppState>('update_todo_text', { id, text }),
  setTodoDue: (id: string, due: string | null) => invoke<AppState>('set_todo_due', { id, due }),
  toggleTodoPin: (id: string) => invoke<AppState>('toggle_todo_pin', { id }),
  moveTodo: (id: string, delta: number) => invoke<AppState>('move_todo', { id, delta }),
  moveTodoToCategory: (todoId: string, targetCatId: string) =>
    invoke<AppState>('move_todo_to_category', { todoId, targetCatId }),
  reorderTodo: (fromId: string, toId: string) => invoke<AppState>('reorder_todo', { fromId, toId }),
  clearCompleted: () => invoke<AppState>('clear_completed'),
  toggleCompletedCollapsed: () => invoke<AppState>('toggle_completed_collapsed'),
  toggleSubtasksCollapsed: (id: string) => invoke<AppState>('toggle_subtasks_collapsed', { id }),
  addSubtask: (id: string) => invoke<AppState>('add_subtask', { id }),
  toggleSubtask: (id: string, subtaskId: string) =>
    invoke<AppState>('toggle_subtask', { id, subtaskId }),
  deleteSubtask: (id: string, subtaskId: string) =>
    invoke<AppState>('delete_subtask', { id, subtaskId }),
  updateSubtaskText: (id: string, subtaskId: string, text: string) =>
    invoke<AppState>('update_subtask_text', { id, subtaskId, text }),
  createCategory: (kind: string) => invoke<AppState>('create_category', { kind }),
  deleteCategory: (index: number) => invoke<AppState>('delete_category', { index }),
  toggleTimelineTab: () => invoke<AppState>('toggle_timeline_tab'),
  toggleSecretTab: () => invoke<AppState>('toggle_secret_tab'),
  renameCategory: (index: number, name: string) =>
    invoke<AppState>('rename_category', { index, name }),
  moveCategory: (index: number, delta: number) =>
    invoke<AppState>('move_category', { index, delta }),
  // 带上分类 id：防抖写入落地时用户可能已经切走，后端不能再按 active_index 猜。
  updateMemo: (catId: string, text: string) => invoke<AppState>('update_memo', { catId, text }),
  unlockSecret: (pin: string) => invoke<string>('unlock_secret', { pin }),
  getSecretText: () => invoke<string>('get_secret_text'),
  setSecretPin: (pin: string, text: string, oldPin?: string) =>
    invoke<AppState>('set_secret_pin', { pin, text, oldPin }),
  updateSecretMemo: (catId: string, text: string) =>
    invoke<void>('update_secret_memo', { catId, text }),
  lockSecret: () => invoke<AppState>('lock_secret'),
  setTimelineScope: (scope: string) => invoke<AppState>('set_timeline_scope', { scope }),
  setTimelinePeriod: (period: string) => invoke<AppState>('set_timeline_period', { period }),
  addTimelineItem: (catId: string, text: string, due: string | null) =>
    invoke<AppState>('add_timeline_item', { catId, text, due }),
  getTimelinePresets: () => invoke<Preset[]>('get_timeline_presets'),
  getTimelineGroups: () => invoke<TimelineGroup[]>('get_timeline_groups'),
  getPickerPresets: () => invoke<Preset[]>('get_picker_presets'),
  getMonthGrid: (year: number, month: number) =>
    invoke<DayCell[]>('get_month_grid', { year, month }),
  exportBackup: (includeSecrets: boolean) => invoke<string>('export_backup', { includeSecrets }),
  importBackup: (content: string) => invoke<AppState>('import_backup', { content }),
  undo: () => invoke<AppState>('undo'),
  resetToSeed: () => invoke<AppState>('reset_to_seed'),
  closeWindow: async () => {
    try {
      const win = getCurrentWebviewWindow();
      if (win) {
        await win.hide();
        return;
      }
    } catch {}
    return invoke<void>('close_window');
  },
  exitApp: () => invoke<void>('exit_app'),
  minimizeWindow: async () => {
    try {
      const win = getCurrentWebviewWindow();
      if (win) {
        await win.minimize();
        return;
      }
    } catch {}
    return invoke<void>('minimize_window');
  },
  startDragging: async () => {
    try {
      const win = getCurrentWebviewWindow();
      if (win) {
        await win.startDragging();
        return;
      }
    } catch {}
    return invoke<void>('start_dragging');
  },
  getWindowDockInfo: () => invoke<DockInfo>('get_window_dock_info'),
  setWindowDockState: (side: DockSide, state: DockState, tabWidth?: number) =>
    invoke<void>('set_window_dock_state', { side, state, tabWidth }),
  saveWindowGeometry: () => invoke<void>('save_window_geometry'),
};
