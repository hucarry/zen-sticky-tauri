// ==========================================================================
// Zen Sticky - Tauri Application JavaScript
// ==========================================================================

const invoke = window.__TAURI__?.core?.invoke || (async (cmd, args) => {
  console.log(`[Mock Invoke] ${cmd}`, args);
  return null;
});

// App State
let state = {
  categories: [],
  active_index: 0,
  is_pinned: false,
};
let palettes = [];
let selectedTodoIdForPicker = null;
let pickerDate = new Date();
let pickerSelectedDate = new Date();
let isMemoPreviewing = false;

// DOM Elements
const body = document.body;
const headerTitle = document.getElementById('headerTitle');
const headerBadge = document.getElementById('headerBadge');
const btnMore = document.getElementById('btnMore');
const btnTheme = document.getElementById('btnTheme');
const btnPin = document.getElementById('btnPin');
const btnMinimize = document.getElementById('btnMinimize');
const btnClose = document.getElementById('btnClose');
const tabList = document.getElementById('tabList');

const todoView = document.getElementById('todoView');
const timelineView = document.getElementById('timelineView');
const memoView = document.getElementById('memoView');
const secretView = document.getElementById('secretView');

const todoInput = document.getElementById('todoInput');
const btnAddTodo = document.getElementById('btnAddTodo');
const todoList = document.getElementById('todoList');
const completedSection = document.getElementById('completedSection');
const completedToggle = document.getElementById('completedToggle');
const completedLabel = document.getElementById('completedLabel');
const completedList = document.getElementById('completedList');
const btnClearCompleted = document.getElementById('btnClearCompleted');

const periodPills = document.getElementById('periodPills');
const timelineBuckets = document.getElementById('timelineBuckets');
const btnOpenAddTimeline = document.getElementById('btnOpenAddTimeline');

const memoTextarea = document.getElementById('memoTextarea');
const memoPreview = document.getElementById('memoPreview');
const btnToggleMemoPreview = document.getElementById('btnToggleMemoPreview');

const secretLockScreen = document.getElementById('secretLockScreen');
const secretUnlockedScreen = document.getElementById('secretUnlockedScreen');
const pinInput = document.getElementById('pinInput');
const btnUnlockSecret = document.getElementById('btnUnlockSecret');
const secretErrorMsg = document.getElementById('secretErrorMsg');
const btnLockSecretNow = document.getElementById('btnLockSecretNow');
const secretTextarea = document.getElementById('secretTextarea');

const footerStats = document.getElementById('footerStats');
const footerSaveStatus = document.getElementById('footerSaveStatus');

const timePickerModal = document.getElementById('timePickerModal');
const btnCloseTimePicker = document.getElementById('btnCloseTimePicker');
const pickerPresetChips = document.getElementById('pickerPresetChips');
const calPrevMonth = document.getElementById('calPrevMonth');
const calNextMonth = document.getElementById('calNextMonth');
const calMonthTitle = document.getElementById('calMonthTitle');
const calGrid = document.getElementById('calGrid');
const clockSelect = document.getElementById('clockSelect');
const btnClearDue = document.getElementById('btnClearDue');
const btnConfirmDue = document.getElementById('btnConfirmDue');

const newCategoryMenu = document.getElementById('newCategoryMenu');
const moreMenu = document.getElementById('moreMenu');
const btnMenuUndo = document.getElementById('btnMenuUndo');
const btnMenuExport = document.getElementById('btnMenuExport');
const btnMenuImport = document.getElementById('btnMenuImport');
const btnMenuDeleteCat = document.getElementById('btnMenuDeleteCat');
const importFileInput = document.getElementById('importFileInput');
const toastContainer = document.getElementById('toastContainer');

// ==========================================================================
// Initialization
// ==========================================================================
async function init() {
  try {
    const data = await invoke('get_initial_data');
    if (data) {
      state = data.state;
      palettes = data.palettes || [];
    }
  } catch (err) {
    console.error('Failed to get initial data:', err);
  }
  setupEventListeners();
  render();
}

function getActiveCategory() {
  if (!state.categories || state.categories.length === 0) return null;
  const idx = Math.min(state.active_index, state.categories.length - 1);
  return state.categories[idx];
}

// ==========================================================================
// Rendering
// ==========================================================================
function render() {
  const currentCat = getActiveCategory();
  if (!currentCat) return;

  // 1. Theme
  const palette = palettes[currentCat.theme_index % palettes.length] || { id: 'lavender' };
  body.className = `theme-${palette.id}`;

  // 2. Header
  headerTitle.textContent = currentCat.name;
  const typeMap = { todo: '待办', timeline: '时间线', normal: '记事', secret: '私密' };
  headerBadge.textContent = typeMap[currentCat.cat_type] || '便签';
  btnPin.classList.toggle('is-active', state.is_pinned);

  // 3. Tab List
  renderTabs();

  // 4. View Panels
  todoView.classList.add('hidden');
  timelineView.classList.add('hidden');
  memoView.classList.add('hidden');
  secretView.classList.add('hidden');

  switch (currentCat.cat_type) {
    case 'todo':
      todoView.classList.remove('hidden');
      renderTodoView(currentCat);
      break;
    case 'timeline':
      timelineView.classList.remove('hidden');
      renderTimelineView(currentCat);
      break;
    case 'normal':
      memoView.classList.remove('hidden');
      renderMemoView(currentCat);
      break;
    case 'secret':
      secretView.classList.remove('hidden');
      renderSecretView(currentCat);
      break;
  }

  // 5. Footer Stats
  renderFooter(currentCat);
}

function renderTabs() {
  tabList.innerHTML = '';
  state.categories.forEach((cat, index) => {
    const btn = document.createElement('button');
    btn.className = `tab-btn ${index === state.active_index ? 'active' : ''}`;
    const shortName = cat.name.trim().slice(0, 2) || '..';
    btn.textContent = shortName;
    btn.title = cat.name;
    btn.addEventListener('click', async () => {
      state = await invoke('set_active_category', { index });
      render();
    });
    tabList.appendChild(btn);
  });

  const addBtn = document.createElement('button');
  addBtn.className = 'tab-add-btn';
  addBtn.innerHTML = '+';
  addBtn.title = '新建分类';
  addBtn.addEventListener('click', (e) => {
    e.stopPropagation();
    toggleMenu(newCategoryMenu);
  });
  tabList.appendChild(addBtn);
}

// Markdown formatting helper
function formatInlineMarkdown(text) {
  if (!text) return '';
  let escaped = text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');

  return escaped
    .replace(/\*\*(.+?)\*\*/g, '<b>$1</b>')
    .replace(/~~(.+?)~~/g, '<s>$1</s>')
    .replace(/\+\+(.+?)\+\+/g, '<u>$1</u>')
    .replace(/~(.+?)~/g, '<u style="color:#fb7185">$1</u>')
    .replace(/\*(.+?)\*/g, '<i>$1</i>')
    .replace(/`(.+?)`/g, '<code style="background:rgba(0,0,0,0.06);padding:1px 4px;border-radius:3px;">$1</code>');
}

function formatSmartDue(dueStr) {
  if (!dueStr) return '待定';
  const due = new Date(dueStr);
  const now = new Date();
  const isToday = due.toDateString() === now.toDateString();
  const pad = (n) => String(n).padStart(2, '0');
  const time = `${pad(due.getHours())}:${pad(due.getMinutes())}`;
  if (isToday) return `今日 ${time}`;
  return `${due.getMonth() + 1}月${due.getDate()}日 ${time}`;
}

function renderTodoView(cat) {
  todoList.innerHTML = '';
  completedList.innerHTML = '';

  const activeItems = (cat.todo_items || []).filter(i => !i.completed);
  const completedItems = (cat.todo_items || []).filter(i => i.completed);

  // Active items
  activeItems.forEach(item => {
    todoList.appendChild(createTodoElement(item));
  });

  // Completed items
  completedLabel.textContent = `已完成 (${completedItems.length})`;
  if (completedItems.length > 0 && !cat.is_completed_collapsed) {
    completedList.classList.remove('hidden');
    completedItems.forEach(item => {
      completedList.appendChild(createTodoElement(item));
    });
  } else {
    completedList.classList.add('hidden');
  }
}

function createTodoElement(item) {
  const el = document.createElement('div');
  el.className = `todo-item ${item.completed ? 'completed' : ''} ${item.is_pinned ? 'is-pinned' : ''}`;

  const mainRow = document.createElement('div');
  mainRow.className = 'todo-main-row';

  const checkbox = document.createElement('div');
  checkbox.className = `todo-checkbox ${item.completed ? 'checked' : ''}`;
  if (item.completed) {
    checkbox.innerHTML = '<svg viewBox="0 0 24 24"><path d="M 5 13 L 9 17 L 19 7" fill="none" stroke="currentColor" stroke-width="3"/></svg>';
  }
  checkbox.addEventListener('click', async () => {
    state = await invoke('toggle_todo', { id: item.id });
    render();
  });

  const textSpan = document.createElement('div');
  textSpan.className = 'todo-text';
  textSpan.innerHTML = formatInlineMarkdown(item.text);
  textSpan.contentEditable = true;
  textSpan.addEventListener('blur', async () => {
    if (textSpan.innerText.trim() !== item.text) {
      state = await invoke('update_todo_text', { id: item.id, text: textSpan.innerText });
      render();
    }
  });

  const dueChip = document.createElement('div');
  const isOverdue = item.due_at && new Date(item.due_at) < new Date() && !item.completed;
  dueChip.className = `due-chip ${isOverdue ? 'overdue' : ''}`;
  dueChip.textContent = formatSmartDue(item.due_at);
  dueChip.addEventListener('click', () => {
    openTimePicker(item.id, item.due_at);
  });

  mainRow.appendChild(checkbox);
  mainRow.appendChild(textSpan);
  mainRow.appendChild(dueChip);
  el.appendChild(mainRow);

  // Subtasks
  if (item.subtasks && item.subtasks.length > 0) {
    const subContainer = document.createElement('div');
    subContainer.className = 'subtasks-container';
    item.subtasks.forEach(st => {
      const stEl = document.createElement('div');
      stEl.className = `subtask-item ${st.completed ? 'completed' : ''}`;

      const stBox = document.createElement('div');
      stBox.className = `subtask-checkbox ${st.completed ? 'checked' : ''}`;
      if (st.completed) {
        stBox.innerHTML = '<svg viewBox="0 0 24 24"><path d="M 5 13 L 9 17 L 19 7" fill="none" stroke="currentColor" stroke-width="3"/></svg>';
      }
      stBox.addEventListener('click', async () => {
        state = await invoke('toggle_subtask', { id: item.id, subtaskId: st.id });
        render();
      });

      const stText = document.createElement('span');
      stText.className = 'subtask-text';
      stText.textContent = st.text;
      stText.contentEditable = true;
      stText.addEventListener('blur', async () => {
        if (stText.innerText.trim() !== st.text) {
          state = await invoke('update_subtask_text', { id: item.id, subtaskId: st.id, text: stText.innerText });
          render();
        }
      });

      stEl.appendChild(stBox);
      stEl.appendChild(stText);
      subContainer.appendChild(stEl);
    });
    el.appendChild(subContainer);
  }

  return el;
}

function renderTimelineView(cat) {
  timelineBuckets.innerHTML = '';
  // Aggregate items across all todo categories
  const allItems = [];
  state.categories.filter(c => c.cat_type === 'todo').forEach(c => {
    (c.todo_items || []).forEach(item => {
      allItems.push({ ...item, categoryName: c.name });
    });
  });

  // Group by basic buckets
  const now = new Date();
  const buckets = {
    today: { title: '📌 今日待办', items: [] },
    tomorrow: { title: '📅 明日待办', items: [] },
    thisWeek: { title: '🗓️ 本周后续', items: [] },
    someday: { title: '⏳ 待定安排', items: [] },
  };

  allItems.forEach(i => {
    if (!i.due_at) {
      buckets.someday.items.push(i);
    } else {
      const d = new Date(i.due_at);
      if (d.toDateString() === now.toDateString()) {
        buckets.today.items.push(i);
      } else if (d > now) {
        buckets.thisWeek.items.push(i);
      } else {
        buckets.today.items.push(i);
      }
    }
  });

  Object.values(buckets).forEach(b => {
    if (b.items.length === 0) return;
    const group = document.createElement('div');
    group.className = 'bucket-group';

    const header = document.createElement('div');
    header.className = 'bucket-header';
    header.textContent = `${b.title} (${b.items.length})`;
    group.appendChild(header);

    b.items.forEach(item => {
      group.appendChild(createTodoElement(item));
    });
    timelineBuckets.appendChild(group);
  });
}

function renderMemoView(cat) {
  memoTextarea.value = cat.memo_text || '';
  if (isMemoPreviewing) {
    memoTextarea.classList.add('hidden');
    memoPreview.classList.remove('hidden');
    memoPreview.innerHTML = parseMarkdownToHtml(cat.memo_text || '');
  } else {
    memoTextarea.classList.remove('hidden');
    memoPreview.classList.add('hidden');
  }
}

function parseMarkdownToHtml(md) {
  return md
    .replace(/^### (.*$)/gim, '<h3>$1</h3>')
    .replace(/^## (.*$)/gim, '<h2>$1</h2>')
    .replace(/^# (.*$)/gim, '<h1>$1</h1>')
    .replace(/^> (.*$)/gim, '<blockquote>$1</blockquote>')
    .replace(/\*\*(.*)\*\*/gim, '<b>$1</b>')
    .replace(/\*(.*)\*/gim, '<i>$1</i>')
    .replace(/~~(.*)~~/gim, '<s>$1</s>')
    .replace(/\n$/gim, '<br />')
    .replace(/\n/gim, '<br />');
}

function renderSecretView(cat) {
  if (cat.unlocked_text !== undefined && cat.unlocked_text !== null) {
    secretLockScreen.classList.add('hidden');
    secretUnlockedScreen.classList.remove('hidden');
    secretTextarea.value = cat.unlocked_text;
  } else {
    secretLockScreen.classList.remove('hidden');
    secretUnlockedScreen.classList.add('hidden');
    pinInput.value = '';
    secretErrorMsg.classList.add('hidden');
  }
}

function renderFooter(cat) {
  if (cat.cat_type === 'todo') {
    const pending = (cat.todo_items || []).filter(i => !i.completed).length;
    const done = (cat.todo_items || []).filter(i => i.completed).length;
    footerStats.textContent = `${pending} 待办 · ${done} 已完成`;
  } else if (cat.cat_type === 'normal') {
    const len = (cat.memo_text || '').length;
    footerStats.textContent = `${len} 字符`;
  } else if (cat.cat_type === 'secret') {
    footerStats.textContent = cat.unlocked_text !== undefined ? '🔓 已解锁' : '🔒 已加密保护';
  } else {
    footerStats.textContent = 'Zen Sticky';
  }
}

// ==========================================================================
// Event Listeners
// ==========================================================================
function setupEventListeners() {
  // Title Bar Actions
  btnTheme.addEventListener('click', async () => {
    state = await invoke('next_theme');
    render();
  });

  btnPin.addEventListener('click', async () => {
    const isPinned = await invoke('toggle_pin');
    state.is_pinned = isPinned;
    btnPin.classList.toggle('is-active', isPinned);
  });

  btnMinimize.addEventListener('click', async () => {
    await invoke('minimize_window');
  });

  btnClose.addEventListener('click', async () => {
    await invoke('close_window');
  });

  btnMore.addEventListener('click', (e) => {
    e.stopPropagation();
    toggleMenu(moreMenu);
  });

  // Add Todo
  const submitTodo = async () => {
    const text = todoInput.value.trim();
    if (text) {
      state = await invoke('add_todo', { text });
      todoInput.value = '';
      render();
    }
  };
  btnAddTodo.addEventListener('click', submitTodo);
  todoInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') submitTodo();
  });

  // Completed Accordion
  completedToggle.addEventListener('click', async (e) => {
    if (e.target.id === 'btnClearCompleted') return;
    state = await invoke('toggle_completed_collapsed');
    render();
  });

  btnClearCompleted.addEventListener('click', async (e) => {
    e.stopPropagation();
    state = await invoke('clear_completed');
    showToast('已清空所有已完成待办', async () => {
      state = await invoke('undo');
      render();
    });
    render();
  });

  // Memo Formatting
  document.querySelectorAll('.memo-toolbar .tool-btn[data-format]').forEach(btn => {
    btn.addEventListener('click', () => {
      const format = btn.getAttribute('data-format');
      wrapTextareaSelection(memoTextarea, format);
    });
  });

  btnToggleMemoPreview.addEventListener('click', () => {
    isMemoPreviewing = !isMemoPreviewing;
    btnToggleMemoPreview.textContent = isMemoPreviewing ? '源码' : '预览';
    render();
  });

  memoTextarea.addEventListener('input', async () => {
    state = await invoke('update_memo', { text: memoTextarea.value });
  });

  // Secret View Actions
  btnUnlockSecret.addEventListener('click', async () => {
    const pin = pinInput.value.trim();
    if (!pin) return;
    try {
      const text = await invoke('unlock_secret', { pin });
      const currentCat = getActiveCategory();
      if (currentCat) currentCat.unlocked_text = text;
      render();
    } catch (err) {
      secretErrorMsg.textContent = err.toString();
      secretErrorMsg.classList.remove('hidden');
    }
  });

  pinInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') btnUnlockSecret.click();
  });

  btnLockSecretNow.addEventListener('click', async () => {
    state = await invoke('lock_secret');
    const currentCat = getActiveCategory();
    if (currentCat) currentCat.unlocked_text = undefined;
    render();
  });

  secretTextarea.addEventListener('input', async () => {
    try {
      await invoke('update_secret_memo', { text: secretTextarea.value });
    } catch (err) {
      console.error(err);
    }
  });

  // New Category Menu
  document.querySelectorAll('#newCategoryMenu .menu-item').forEach(item => {
    item.addEventListener('click', async () => {
      const kind = item.getAttribute('data-type');
      state = await invoke('create_category', { kind });
      closeAllMenus();
      render();
    });
  });

  // More Menu Actions
  btnMenuUndo.addEventListener('click', async () => {
    try {
      state = await invoke('undo');
      closeAllMenus();
      render();
      showToast('已撤销上一步操作');
    } catch (err) {
      showToast(err.toString());
    }
  });

  btnMenuExport.addEventListener('click', async () => {
    closeAllMenus();
    try {
      const json = await invoke('export_backup');
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `zen_sticky_backup_${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      showToast('备份已成功导出！');
    } catch (err) {
      showToast(`导出失败: ${err}`);
    }
  });

  btnMenuImport.addEventListener('click', () => {
    closeAllMenus();
    importFileInput.click();
  });

  importFileInput.addEventListener('change', async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = async (evt) => {
      try {
        state = await invoke('import_backup', { content: evt.target.result });
        render();
        showToast('备份数据已成功恢复！');
      } catch (err) {
        showToast(`导入失败: ${err}`);
      }
    };
    reader.readAsText(file);
  });

  btnMenuDeleteCat.addEventListener('click', async () => {
    closeAllMenus();
    if (confirm('确定要删除当前分类吗？')) {
      state = await invoke('delete_category', { index: state.active_index });
      render();
      showToast('分类已删除');
    }
  });

  // Global Keyboard Shortcuts
  window.addEventListener('keydown', async (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key === 'z') {
      e.preventDefault();
      try {
        state = await invoke('undo');
        render();
        showToast('已撤销上一步操作');
      } catch (err) {}
    }
  });

  document.addEventListener('click', () => {
    closeAllMenus();
  });
}

function toggleMenu(menu) {
  const isHidden = menu.classList.contains('hidden');
  closeAllMenus();
  if (isHidden) menu.classList.remove('hidden');
}

function closeAllMenus() {
  newCategoryMenu.classList.add('hidden');
  moreMenu.classList.add('hidden');
}

function wrapTextareaSelection(textarea, format) {
  const start = textarea.selectionStart;
  const end = textarea.selectionEnd;
  const val = textarea.value;
  const sel = val.substring(start, end);

  const tags = {
    bold: ['**', '**'],
    italic: ['*', '*'],
    underline: ['<u>', '</u>'],
    wavy: ['~', '~'],
    strike: ['~~', '~~'],
    heading: ['## ', ''],
    list: ['- ', ''],
    quote: ['> ', ''],
    code: ['`', '`'],
  };

  const [open, close] = tags[format] || ['', ''];
  textarea.value = val.substring(0, start) + open + sel + close + val.substring(end);
  textarea.dispatchEvent(new Event('input'));
  textarea.focus();
  textarea.setSelectionRange(start + open.length, end + open.length);
}

// ==========================================================================
// Time Picker Modal
// ==========================================================================
async function openTimePicker(todoId, currentDue) {
  selectedTodoIdForPicker = todoId;
  timePickerModal.classList.remove('hidden');
  renderCalendar();

  // Presets
  try {
    const presets = await invoke('get_picker_presets');
    pickerPresetChips.innerHTML = '';
    presets.forEach(p => {
      const chip = document.createElement('div');
      chip.className = 'preset-chip';
      chip.textContent = p.label;
      chip.addEventListener('click', async () => {
        state = await invoke('set_todo_due', { id: selectedTodoIdForPicker, due: p.due });
        timePickerModal.classList.add('hidden');
        render();
      });
      pickerPresetChips.appendChild(chip);
    });
  } catch (err) {}
}

btnCloseTimePicker.addEventListener('click', () => {
  timePickerModal.classList.add('hidden');
});

btnClearDue.addEventListener('click', async () => {
  if (selectedTodoIdForPicker) {
    state = await invoke('set_todo_due', { id: selectedTodoIdForPicker, due: null });
    timePickerModal.classList.add('hidden');
    render();
  }
});

btnConfirmDue.addEventListener('click', async () => {
  if (selectedTodoIdForPicker) {
    const [h, m] = clockSelect.value.split(':');
    const d = new Date(pickerSelectedDate);
    d.setHours(parseInt(h, 10), parseInt(m, 10), 0);
    const pad = (n) => String(n).padStart(2, '0');
    const iso = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
    state = await invoke('set_todo_due', { id: selectedTodoIdForPicker, due: iso });
    timePickerModal.classList.add('hidden');
    render();
  }
});

async function renderCalendar() {
  const y = pickerDate.getFullYear();
  const m = pickerDate.getMonth() + 1;
  calMonthTitle.textContent = `${y}年 ${m}月`;

  try {
    const grid = await invoke('get_month_grid', { year: y, month: m });
    calGrid.innerHTML = '';
    grid.forEach(cell => {
      const cellEl = document.createElement('div');
      cellEl.className = `cal-cell ${cell.is_today ? 'is-today' : ''} ${!cell.in_month ? 'out-month' : ''}`;
      cellEl.textContent = cell.day;
      cellEl.addEventListener('click', () => {
        pickerSelectedDate = new Date(cell.date);
        document.querySelectorAll('.cal-cell').forEach(c => c.classList.remove('is-selected'));
        cellEl.classList.add('is-selected');
      });
      calGrid.appendChild(cellEl);
    });
  } catch (err) {}
}

calPrevMonth.addEventListener('click', () => {
  pickerDate.setMonth(pickerDate.getMonth() - 1);
  renderCalendar();
});

calNextMonth.addEventListener('click', () => {
  pickerDate.setMonth(pickerDate.getMonth() + 1);
  renderCalendar();
});

// Toast notification
function showToast(msg, onUndo) {
  const toast = document.createElement('div');
  toast.className = 'toast';
  toast.innerHTML = `<span>${msg}</span>`;

  if (onUndo) {
    const btn = document.createElement('button');
    btn.className = 'toast-btn';
    btn.textContent = '撤销';
    btn.addEventListener('click', () => {
      onUndo();
      toast.remove();
    });
    toast.appendChild(btn);
  }

  toastContainer.appendChild(toast);
  setTimeout(() => {
    toast.style.opacity = '0';
    setTimeout(() => toast.remove(), 300);
  }, 4000);
}

// Start application
window.addEventListener('DOMContentLoaded', init);
