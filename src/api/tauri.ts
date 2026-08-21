import type { AppState, InitPayload, Preset, DayCell } from '../types';

declare global {
  interface Window {
    __TAURI__?: {
      core: {
        invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
      };
    };
  }
}

const invoke = async <T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
  if (window.__TAURI__?.core?.invoke) {
    return window.__TAURI__.core.invoke<T>(cmd, args);
  }
  console.warn(`[Mock Invoke] ${cmd}`, args);
  return null as unknown as T;
};

export const api = {
  getInitialData: () => invoke<InitPayload>('get_initial_data'),
  setActiveCategory: (index: number) => invoke<AppState>('set_active_category', { index }),
  nextTheme: () => invoke<AppState>('next_theme'),
  setTheme: (themeIndex: number) => invoke<AppState>('set_theme', { themeIndex }),
  togglePin: () => invoke<boolean>('toggle_pin'),
  addTodo: (text: string) => invoke<AppState>('add_todo', { text }),
  toggleTodo: (id: string) => invoke<AppState>('toggle_todo', { id }),
  deleteTodo: (id: string) => invoke<AppState>('delete_todo', { id }),
  updateTodoText: (id: string, text: string) => invoke<AppState>('update_todo_text', { id, text }),
  setTodoDue: (id: string, due: string | null) => invoke<AppState>('set_todo_due', { id, due }),
  toggleTodoPin: (id: string) => invoke<AppState>('toggle_todo_pin', { id }),
  moveTodo: (id: string, delta: number) => invoke<AppState>('move_todo', { id, delta }),
  reorderTodo: (fromId: string, toId: string) => invoke<AppState>('reorder_todo', { fromId, toId }),
  clearCompleted: () => invoke<AppState>('clear_completed'),
  toggleCompletedCollapsed: () => invoke<AppState>('toggle_completed_collapsed'),
  toggleSubtasksCollapsed: (id: string) => invoke<AppState>('toggle_subtasks_collapsed', { id }),
  addSubtask: (id: string) => invoke<AppState>('add_subtask', { id }),
  toggleSubtask: (id: string, subtaskId: string) => invoke<AppState>('toggle_subtask', { id, subtaskId }),
  deleteSubtask: (id: string, subtaskId: string) => invoke<AppState>('delete_subtask', { id, subtaskId }),
  updateSubtaskText: (id: string, subtaskId: string, text: string) =>
    invoke<AppState>('update_subtask_text', { id, subtaskId, text }),
  createCategory: (kind: string) => invoke<AppState>('create_category', { kind }),
  deleteCategory: (index: number) => invoke<AppState>('delete_category', { index }),
  renameCategory: (index: number, name: string) => invoke<AppState>('rename_category', { index, name }),
  moveCategory: (index: number, delta: number) => invoke<AppState>('move_category', { index, delta }),
  updateMemo: (text: string) => invoke<AppState>('update_memo', { text }),
  unlockSecret: (pin: string) => invoke<string>('unlock_secret', { pin }),
  setSecretPin: (pin: string, text: string) => invoke<AppState>('set_secret_pin', { pin, text }),
  updateSecretMemo: (text: string) => invoke<void>('update_secret_memo', { text }),
  lockSecret: () => invoke<AppState>('lock_secret'),
  setTimelineScope: (scope: string) => invoke<AppState>('set_timeline_scope', { scope }),
  setTimelinePeriod: (period: string) => invoke<AppState>('set_timeline_period', { period }),
  addTimelineItem: (catId: string, text: string, due: string | null) =>
    invoke<AppState>('add_timeline_item', { catId, text, due }),
  getTimelinePresets: () => invoke<Preset[]>('get_timeline_presets'),
  getPickerPresets: () => invoke<Preset[]>('get_picker_presets'),
  getMonthGrid: (year: number, month: number) => invoke<DayCell[]>('get_month_grid', { year, month }),
  exportBackup: () => invoke<string>('export_backup'),
  importBackup: (content: string) => invoke<AppState>('import_backup', { content }),
  undo: () => invoke<AppState>('undo'),
  closeWindow: () => invoke<void>('close_window'),
  minimizeWindow: () => invoke<void>('minimize_window'),
  startDragging: () => invoke<void>('start_dragging'),
};
