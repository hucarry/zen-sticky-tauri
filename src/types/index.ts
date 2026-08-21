export type CategoryType = 'todo' | 'timeline' | 'normal' | 'secret';

export interface Subtask {
  id: string;
  text: string;
  completed: boolean;
}

export interface TodoItem {
  id: string;
  text: string;
  due_at: string | null;
  completed: boolean;
  is_pinned: boolean;
  subtasks: Subtask[];
  subtasks_collapsed: boolean;
}

export interface SecretBox {
  salt: string;
  nonce: string;
  ciphertext: string;
}

export interface Category {
  id: string;
  cat_type: CategoryType;
  name: string;
  theme_index: number;
  todo_items: TodoItem[];
  is_completed_collapsed: boolean;
  memo_text: string;
  memo_image_path: string;
  timeline_scope: string;
  timeline_period: string;
  /**
   * 是否已设过 PIN。密文信封本身不会进入 IPC 载荷 —— 前端只需要这个布尔值，
   * 送出 salt/nonce/ciphertext 等于白送一份可离线爆破的材料。
   */
  pin_is_set: boolean;
  /**
   * 解锁后的正文。后端标了 serde(skip)，永远不会随状态下发；
   * 这个字段由前端在 unlockSecret 返回后自行维护。
   */
  unlocked_text?: string;
}

export interface Geometry {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AppState {
  schema_version: number;
  categories: Category[];
  active_index: number;
  is_pinned: boolean;
  window_geometry?: Geometry;
}

export interface PaletteDef {
  id: string;
  name: string;
  tab_color: string;
  bg: string;
  border: string;
  text: string;
  is_dark: boolean;
}

export interface InitPayload {
  state: AppState;
  palettes: PaletteDef[];
  now_iso: string;
  /** 加载期告警（数据损坏已回退等），仅首次调用返回。 */
  warning: string | null;
}

export interface Preset {
  label: string;
  due: string | null;
  color: string;
}

export interface DayCell {
  date: string;
  day: number;
  in_month: boolean;
  is_today: boolean;
  is_weekend: boolean;
}

/** 时间轴的一行。分桶与文案全部由后端 datetime::classify / format_smart 算好。 */
export interface TimelineRow {
  id: string;
  cat_id: string;
  cat_name: string;
  text: string;
  due_at: string | null;
  due_label: string;
  completed: boolean;
  is_overdue: boolean;
}

export interface TimelineGroup {
  id: string;
  title: string;
  rows: TimelineRow[];
}

export type DockSide = 'none' | 'right' | 'left';
export type DockState = 'expanded' | 'collapsed';

export interface DockInfo {
  side: DockSide;
  is_near_edge: boolean;
  screen_width: number;
  screen_height: number;
  window_x: number;
  window_y: number;
  window_width: number;
  window_height: number;
}

