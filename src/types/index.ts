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
  is_hidden?: boolean;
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
   * 本次会话是否已解锁。同样是后端派生的标记。
   *
   * 此前前端靠 `unlocked_text !== undefined` 自己记，但那个字段是 serde(skip)，
   * 任何快照里都没有它 —— 于是切分类、换主题、撤销等任何一次状态重赋值都会把
   * 解锁态冲掉，界面弹回锁屏而后端会话仍然握着 PIN。解锁态的权威在后端。
   *
   * 明文正文不在这里：它只经 unlockSecret / getSecretText 两条命令过桥，
   * 由 App.vue 的独立 ref 持有，不挂在会被整体替换的 state 对象上。
   */
  is_unlocked: boolean;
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
