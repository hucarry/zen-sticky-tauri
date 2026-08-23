import type { AppState, Category, CategoryType, PaletteDef, TodoItem } from '../types';

const STORAGE_KEY = 'zen-sticky-mock-state';
const SECRET_TEXTS = new Map<string, string>();
const SECRET_PINS = new Map<string, string>();
let undoState: AppState | null = null;
let cachedState: AppState | null = null;

const MOCK_PALETTES: PaletteDef[] = [
  {
    id: 'pure_white',
    name: '极简白',
    tab_color: '#94a3b8',
    bg: '#ffffff',
    border: '#e2e8f0',
    text: '#1e293b',
    is_dark: false,
  },
  {
    id: 'warm_paper',
    name: '暖阳纸',
    tab_color: '#fbbf24',
    bg: '#fffdf5',
    border: '#fef3c7',
    text: '#451a03',
    is_dark: false,
  },
  {
    id: 'ice_blue',
    name: '静谧蓝',
    tab_color: '#60a5fa',
    bg: '#f4f8ff',
    border: '#dbeafe',
    text: '#1e3a8a',
    is_dark: false,
  },
  {
    id: 'mint_green',
    name: '浅薄荷',
    tab_color: '#34d399',
    bg: '#f2fcf6',
    border: '#d1fae5',
    text: '#064e3b',
    is_dark: false,
  },
  {
    id: 'lavender',
    name: '浅薰紫',
    tab_color: '#a78bfa',
    bg: '#f8f5ff',
    border: '#ede9fe',
    text: '#3b0764',
    is_dark: false,
  },
  {
    id: 'dark_zen',
    name: '暗夜黑',
    tab_color: '#475569',
    bg: '#1e293b',
    border: '#334155',
    text: '#f8fafc',
    is_dark: true,
  },
  {
    id: 'privacy_rose',
    name: '隐私红',
    tab_color: '#f43f5e',
    bg: '#fff1f2',
    border: '#ffe4e6',
    text: '#881337',
    is_dark: false,
  },
];

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function newId(prefix: string): string {
  return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
}

function category(type: CategoryType, name: string): Category {
  return {
    id: newId('cat'),
    cat_type: type,
    name,
    theme_index: type === 'secret' ? 6 : type === 'timeline' ? 2 : 0,
    is_hidden: false,
    todo_items: [],
    is_completed_collapsed: false,
    memo_text: '',
    memo_image_path: '',
    timeline_scope: 'all',
    timeline_period: 'all',
    pin_is_set: false,
    is_unlocked: false,
  };
}

function seed(): AppState {
  const todo = category('todo', '待办清单');
  todo.todo_items = [
    {
      id: newId('td'),
      text: '浏览器 Mock 示例任务',
      due_at: null,
      completed: false,
      is_pinned: false,
      subtasks: [],
      subtasks_collapsed: false,
    },
  ];
  const memo = category('normal', '记事');
  memo.memo_text = '## 浏览器调试\n\n当前运行在可交互的 Mock 模式。';
  return {
    schema_version: 3,
    categories: [todo, category('timeline', '时间轴'), memo, category('secret', '私密')],
    active_index: 0,
    is_pinned: false,
  };
}

function getState(): AppState {
  if (typeof localStorage === 'undefined') {
    cachedState ??= seed();
    return cachedState;
  }
  if (!cachedState) {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      cachedState = raw ? (JSON.parse(raw) as AppState) : seed();
    } catch {
      cachedState = seed();
    }
  }
  return cachedState;
}

function persist(): AppState {
  const state = getState();
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
    }
  } catch {
    // 浏览器隐私模式可能禁用 localStorage，内存状态仍然可用。
  }
  return clone(state);
}

function current(state: AppState): Category | undefined {
  return state.categories[state.active_index];
}

function todoById(state: AppState, id: string): { item: TodoItem; cat: Category } | undefined {
  for (const cat of state.categories) {
    const item = cat.todo_items.find(todo => todo.id === id);
    if (item) return { item, cat };
  }
  return undefined;
}

function saveMutation(): AppState {
  return persist();
}

function timelineGroups(state: AppState) {
  const timeline = current(state);
  const rows = state.categories.flatMap(cat =>
    cat.cat_type === 'todo'
      ? cat.todo_items
          .filter(item => item.due_at && !item.completed)
          .map(item => ({
            id: item.id,
            cat_id: cat.id,
            cat_name: cat.name,
            text: item.text,
            due_at: item.due_at,
            due_label: item.due_at || '未设时间',
            completed: item.completed,
            is_overdue: false,
          }))
      : []
  );
  if (!timeline || timeline.cat_type !== 'timeline') return [];
  return rows.length ? [{ id: 'mock-all', title: '日程', rows }] : [];
}

function addTodo(state: AppState, text: string, due: string | null = null) {
  const cat = current(state);
  if (!cat || cat.cat_type !== 'todo' || !text.trim()) return;
  cat.todo_items.push({
    id: newId('td'),
    text: text.trim(),
    due_at: due,
    completed: false,
    is_pinned: false,
    subtasks: [],
    subtasks_collapsed: false,
  });
}

function addTodoToCategory(state: AppState, catId: string, text: string, due: string | null) {
  const cat = state.categories.find(item => item.id === catId && item.cat_type === 'todo');
  if (!cat || !text.trim()) return;
  cat.todo_items.push({
    id: newId('td'),
    text: text.trim(),
    due_at: due,
    completed: false,
    is_pinned: false,
    subtasks: [],
    subtasks_collapsed: false,
  });
}

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const state = getState();
  const arg = <V>(name: string) => args[name] as V;

  switch (cmd) {
    case 'get_initial_data':
      return {
        state: clone(state),
        palettes: MOCK_PALETTES,
        now_iso: new Date().toISOString().slice(0, 16),
        warning: null,
      } as T;
    case 'take_save_error':
      return null as T;
    case 'set_active_category':
      state.active_index = Math.min(arg<number>('index'), state.categories.length - 1);
      return saveMutation() as T;
    case 'next_theme':
      if (current(state)) current(state)!.theme_index = (current(state)!.theme_index + 1) % 7;
      return saveMutation() as T;
    case 'set_theme':
    case 'set_category_theme': {
      const cat = cmd === 'set_theme' ? current(state) : state.categories[arg<number>('index')];
      if (cat) cat.theme_index = arg<number>('themeIndex') % 7;
      return saveMutation() as T;
    }
    case 'toggle_pin':
      state.is_pinned = !state.is_pinned;
      persist();
      return state.is_pinned as T;
    case 'add_todo':
      undoState = clone(state);
      addTodo(state, arg<string>('text'));
      return saveMutation() as T;
    case 'toggle_todo': {
      const found = todoById(state, arg<string>('id'));
      if (found) {
        found.item.completed = !found.item.completed;
        if (found.item.completed)
          found.item.subtasks.forEach(subtask => (subtask.completed = true));
      }
      return saveMutation() as T;
    }
    case 'delete_todo':
      state.categories.forEach(
        cat => (cat.todo_items = cat.todo_items.filter(item => item.id !== arg<string>('id')))
      );
      return saveMutation() as T;
    case 'update_todo_text': {
      const found = todoById(state, arg<string>('id'));
      if (found) found.item.text = arg<string>('text').trim();
      return saveMutation() as T;
    }
    case 'set_todo_due': {
      const found = todoById(state, arg<string>('id'));
      if (found) found.item.due_at = arg<string | null>('due');
      return saveMutation() as T;
    }
    case 'toggle_todo_pin': {
      const found = todoById(state, arg<string>('id'));
      if (found) found.item.is_pinned = !found.item.is_pinned;
      return saveMutation() as T;
    }
    case 'move_todo': {
      const found = todoById(state, arg<string>('id'));
      if (found) {
        const index = found.cat.todo_items.indexOf(found.item);
        const target = index + arg<number>('delta');
        if (target >= 0 && target < found.cat.todo_items.length) {
          found.cat.todo_items.splice(index, 1);
          found.cat.todo_items.splice(target, 0, found.item);
        }
      }
      return saveMutation() as T;
    }
    case 'move_todo_to_category': {
      const found = todoById(state, arg<string>('todoId'));
      const target = state.categories.find(cat => cat.id === arg<string>('targetCatId'));
      if (found && target && target.cat_type === 'todo') {
        found.cat.todo_items = found.cat.todo_items.filter(item => item !== found.item);
        target.todo_items.push(found.item);
      }
      return saveMutation() as T;
    }
    case 'clear_completed':
      if (current(state)?.cat_type === 'todo')
        current(state)!.todo_items = current(state)!.todo_items.filter(item => !item.completed);
      return saveMutation() as T;
    case 'toggle_completed_collapsed':
      if (current(state))
        current(state)!.is_completed_collapsed = !current(state)!.is_completed_collapsed;
      return saveMutation() as T;
    case 'toggle_subtasks_collapsed': {
      const found = todoById(state, arg<string>('id'));
      if (found) found.item.subtasks_collapsed = !found.item.subtasks_collapsed;
      return saveMutation() as T;
    }
    case 'add_subtask': {
      const found = todoById(state, arg<string>('id'));
      if (found)
        found.item.subtasks.push({ id: newId('st'), text: '子任务步骤', completed: false });
      return saveMutation() as T;
    }
    case 'toggle_subtask': {
      const found = todoById(state, arg<string>('id'));
      const subtask = found?.item.subtasks.find(item => item.id === arg<string>('subtaskId'));
      if (subtask) subtask.completed = !subtask.completed;
      return saveMutation() as T;
    }
    case 'delete_subtask': {
      const found = todoById(state, arg<string>('id'));
      if (found)
        found.item.subtasks = found.item.subtasks.filter(
          item => item.id !== arg<string>('subtaskId')
        );
      return saveMutation() as T;
    }
    case 'update_subtask_text': {
      const found = todoById(state, arg<string>('id'));
      const subtask = found?.item.subtasks.find(item => item.id === arg<string>('subtaskId'));
      if (subtask) subtask.text = arg<string>('text').trim();
      return saveMutation() as T;
    }
    case 'create_category': {
      const kind = (arg<string>('kind') || 'todo') as CategoryType;
      const names: Record<CategoryType, string> = {
        todo: '新待办',
        timeline: '时间轴',
        normal: '新记事',
        secret: '私密',
      };
      const existing = state.categories.find(
        cat => cat.cat_type === kind && (kind === 'timeline' || kind === 'secret')
      );
      if (existing) state.active_index = state.categories.indexOf(existing);
      else {
        state.categories.push(category(kind, names[kind]));
        state.active_index = state.categories.length - 1;
      }
      return saveMutation() as T;
    }
    case 'delete_category':
      if (state.categories.length > 1) state.categories.splice(arg<number>('index'), 1);
      state.active_index = Math.min(state.active_index, state.categories.length - 1);
      return saveMutation() as T;
    case 'rename_category': {
      const cat = state.categories[arg<number>('index')];
      if (cat && arg<string>('name').trim()) cat.name = arg<string>('name').trim();
      return saveMutation() as T;
    }
    case 'move_category': {
      const index = arg<number>('index');
      const target = index + arg<number>('delta');
      if (target >= 0 && target < state.categories.length) {
        const [cat] = state.categories.splice(index, 1);
        state.categories.splice(target, 0, cat);
        state.active_index = target;
      }
      return saveMutation() as T;
    }
    case 'toggle_timeline_tab':
    case 'toggle_secret_tab': {
      const type = cmd === 'toggle_timeline_tab' ? 'timeline' : 'secret';
      const cat = state.categories.find(item => item.cat_type === type);
      if (cat) cat.is_hidden = !cat.is_hidden;
      return saveMutation() as T;
    }
    case 'update_memo': {
      const cat = state.categories.find(item => item.id === arg<string>('catId'));
      if (cat?.cat_type === 'normal') cat.memo_text = arg<string>('text');
      return saveMutation() as T;
    }
    case 'unlock_secret': {
      const cat = current(state);
      if (
        !cat ||
        cat.cat_type !== 'secret' ||
        !cat.pin_is_set ||
        SECRET_PINS.get(cat.id) !== arg<string>('pin')
      )
        throw new Error('PIN 不正确');
      cat.is_unlocked = true;
      return (SECRET_TEXTS.get(cat.id) || '') as T;
    }
    case 'get_secret_text': {
      const cat = current(state);
      return (cat && cat.is_unlocked ? SECRET_TEXTS.get(cat.id) || '' : '') as T;
    }
    case 'set_secret_pin': {
      const cat = current(state);
      if (cat?.cat_type === 'secret') {
        SECRET_PINS.set(cat.id, arg<string>('pin'));
        SECRET_TEXTS.set(cat.id, arg<string>('text'));
        cat.pin_is_set = true;
        cat.is_unlocked = true;
      }
      return saveMutation() as T;
    }
    case 'update_secret_memo':
      SECRET_TEXTS.set(arg<string>('catId'), arg<string>('text'));
      return undefined as T;
    case 'lock_secret': {
      const cat = current(state);
      if (cat?.cat_type === 'secret') cat.is_unlocked = false;
      return saveMutation() as T;
    }
    case 'set_timeline_scope':
      if (current(state)) current(state)!.timeline_scope = arg<string>('scope');
      return saveMutation() as T;
    case 'set_timeline_period':
      if (current(state)) current(state)!.timeline_period = arg<string>('period');
      return saveMutation() as T;
    case 'add_timeline_item':
      addTodoToCategory(
        state,
        arg<string>('catId'),
        arg<string>('text'),
        arg<string | null>('due')
      );
      return saveMutation() as T;
    case 'get_timeline_groups':
      return timelineGroups(state) as T;
    case 'get_timeline_presets':
    case 'get_picker_presets':
    case 'get_month_grid':
      return [] as T;
    case 'export_backup':
      return JSON.stringify(state, null, 2) as T;
    case 'import_backup':
      Object.assign(state, JSON.parse(arg<string>('content')) as AppState);
      return saveMutation() as T;
    case 'undo':
      if (undoState) {
        Object.assign(state, undoState);
        undoState = null;
      }
      return clone(state) as T;
    case 'reset_to_seed':
      undoState = clone(state);
      cachedState = seed();
      return saveMutation() as T;
    default:
      return undefined as T;
  }
}
