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

const invoke = async <T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
  try {
    return await tauriInvoke<T>(cmd, args);
  } catch (err) {
    if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) {
      console.warn(`[Mock Invoke] ${cmd}`, args);
      return null as unknown as T;
    }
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
  updateMemo: (text: string) => invoke<AppState>('update_memo', { text }),
  unlockSecret: (pin: string) => invoke<string>('unlock_secret', { pin }),
  getSecretText: () => invoke<string>('get_secret_text'),
  setSecretPin: (pin: string, text: string, oldPin?: string) =>
    invoke<AppState>('set_secret_pin', { pin, text, oldPin }),
  updateSecretMemo: (text: string) => invoke<void>('update_secret_memo', { text }),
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
  exportBackup: () => invoke<string>('export_backup'),
  importBackup: (content: string) => invoke<AppState>('import_backup', { content }),
  undo: () => invoke<AppState>('undo'),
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
};
