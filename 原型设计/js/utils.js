/* Zen Sticky — shared utilities */
window.Zen = window.Zen || {};

Zen.escapeHtml = function escapeHtml(str) {
  return String(str || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#039;');
};

Zen.formatTodoText = function formatTodoText(raw) {
  if (!raw) return '';
  let s = String(raw);
  const hasHtml = /<[a-z][\s\S]*>/i.test(s);
  if (!hasHtml) s = Zen.escapeHtml(s);

  s = s.replace(/\*\*(.+?)\*\*/g, '<strong class="font-bold text-slate-900 dark-invert-text">$1</strong>');
  s = s.replace(/~~(.+?)~~/g, '<s class="line-through opacity-60">$1</s>');
  s = s.replace(/\+\+(.+?)\+\+/g, '<u class="straight-underline">$1</u>');
  s = s.replace(/(?<!~)~(?!~)(.+?)(?<!~)~(?!~)/g, '<u class="wavy-underline">$1</u>');
  s = s.replace(/(?<!\*)\*(?!\*)(.+?)(?<!\*)\*(?!\*)/g, '<em class="italic opacity-90">$1</em>');
  s = s.replace(/(?<!_)_(?!_)(.+?)(?<!_)_(?!_)/g, '<em class="italic opacity-90">$1</em>');
  return s;
};

Zen.domToTodoText = function domToTodoText(root) {
  if (!root) return '';
  function walk(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      return node.textContent;
    }
    if (node.nodeType === Node.ELEMENT_NODE) {
      const tag = node.tagName.toLowerCase();
      if (tag === 'br') return '\n';
      let inner = '';
      for (let child of node.childNodes) {
        inner += walk(child);
      }
      if (tag === 'strong' || tag === 'b') return `**${inner}**`;
      if (tag === 'em' || tag === 'i') return `*${inner}*`;
      if (tag === 'u') {
        if (node.classList.contains('wavy-underline')) return `~${inner}~`;
        return `++${inner}++`;
      }
      if (node.classList.contains('wavy-underline')) return `~${inner}~`;
      if (node.classList.contains('straight-underline')) return `++${inner}++`;
      if (tag === 's' || tag === 'del' || tag === 'strike') return `~~${inner}~~`;
      if (tag === 'div' || tag === 'p') return (inner ? '\n' + inner : '');
      return inner;
    }
    return '';
  }
  let result = '';
  for (let child of root.childNodes) {
    result += walk(child);
  }
  return result.trim().replace(/\n+/g, ' ');
};

Zen.placeCaretAtEnd = function placeCaretAtEnd(el) {
  if (!el) return;
  el.focus();
  if (typeof window.getSelection !== 'undefined' && typeof document.createRange !== 'undefined') {
    const range = document.createRange();
    range.selectNodeContents(el);
    range.collapse(false);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
  }
};

Zen.wrapSelectionInInput = function wrapSelectionInInput(input, prefix, suffix = prefix) {
  if (!input) return;
  const start = input.selectionStart;
  const end = input.selectionEnd;
  const val = input.value;
  if (start !== undefined && end !== undefined && start !== end) {
    const selected = val.substring(start, end);
    const replacement = prefix + selected + suffix;
    input.value = val.substring(0, start) + replacement + val.substring(end);
    input.setSelectionRange(start + prefix.length, end + prefix.length);
    input.focus();
  } else {
    const insertTxt = prefix + '重点' + suffix;
    const pos = start !== undefined ? start : val.length;
    input.value = val.substring(0, pos) + insertTxt + val.substring(pos);
    input.setSelectionRange(pos + prefix.length, pos + prefix.length + 2);
    input.focus();
  }
};

Zen.formatSmartDateTime = function formatSmartDateTime(isoStr) {
  if (!isoStr) return '';
  try {
    const d = new Date(isoStr);
    if (isNaN(d.getTime())) return isoStr;
    const now = new Date();
    const pad = (n) => String(n).padStart(2, '0');
    const timeStr = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
    const isToday = d.toDateString() === now.toDateString();
    const tomorrow = new Date(now);
    tomorrow.setDate(tomorrow.getDate() + 1);
    const isTomorrow = d.toDateString() === tomorrow.toDateString();
    const yesterday = new Date(now);
    yesterday.setDate(yesterday.getDate() - 1);
    const isYesterday = d.toDateString() === yesterday.toDateString();
    if (isToday) return `今日 ${timeStr}`;
    if (isTomorrow) return `明日 ${timeStr}`;
    if (isYesterday) return `昨日 ${timeStr}`;
    const month = d.getMonth() + 1;
    const date = d.getDate();
    if (d.getFullYear() === now.getFullYear()) return `${month}月${date}日 ${timeStr}`;
    return `${d.getFullYear()}-${pad(month)}-${pad(date)} ${timeStr}`;
  } catch (e) {
    return isoStr;
  }
};

Zen.isOverdue = function isOverdue(isoStr) {
  if (!isoStr) return false;
  try {
    return new Date(isoStr).getTime() < Date.now();
  } catch (e) {
    return false;
  }
};

Zen.getTimeFilterBounds = function getTimeFilterBounds() {
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0, 0);
  const endOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 23, 59, 59, 999);
  const dayOfWeek = now.getDay();
  const diffToMonday = dayOfWeek === 0 ? -6 : 1 - dayOfWeek;
  const startOfWeek = new Date(now.getFullYear(), now.getMonth(), now.getDate() + diffToMonday, 0, 0, 0, 0);
  const endOfWeek = new Date(startOfWeek);
  endOfWeek.setDate(startOfWeek.getDate() + 6);
  endOfWeek.setHours(23, 59, 59, 999);
  const startOfMonth = new Date(now.getFullYear(), now.getMonth(), 1, 0, 0, 0, 0);
  const endOfMonth = new Date(now.getFullYear(), now.getMonth() + 1, 0, 23, 59, 59, 999);
  return { now, startOfToday, endOfToday, startOfWeek, endOfWeek, startOfMonth, endOfMonth };
};

Zen.classifyItemDateBucket = function classifyItemDateBucket(isoStr, isCompleted = false) {
  if (!isoStr) return { bucket: 'someday', label: '⏳ 待定排期', subLabel: '未定日期', order: 7 };
  const d = new Date(isoStr);
  if (isNaN(d.getTime())) return { bucket: 'someday', label: '⏳ 待定排期', subLabel: '未定日期', order: 7 };
  const bounds = Zen.getTimeFilterBounds();
  const now = bounds.now;
  if (!isCompleted && d < now) {
    return { bucket: 'overdue', label: '🔴 逾期事项', subLabel: '超期未完成', isOverdue: true, order: 0 };
  }
  if (d >= bounds.startOfToday && d <= bounds.endOfToday) {
    return { bucket: 'today', label: `📌 今日待办 (${d.getMonth() + 1}月${d.getDate()}日)`, subLabel: '今日', isToday: true, order: 1 };
  }
  const tomorrowStart = new Date(bounds.startOfToday);
  tomorrowStart.setDate(tomorrowStart.getDate() + 1);
  const tomorrowEnd = new Date(bounds.endOfToday);
  tomorrowEnd.setDate(tomorrowEnd.getDate() + 1);
  if (d >= tomorrowStart && d <= tomorrowEnd) {
    return { bucket: 'tomorrow', label: `📅 明日待办 (${d.getMonth() + 1}月${d.getDate()}日)`, subLabel: '明日', isTomorrow: true, order: 2 };
  }
  const afterTomorrowStart = new Date(bounds.startOfToday);
  afterTomorrowStart.setDate(afterTomorrowStart.getDate() + 2);
  const afterTomorrowEnd = new Date(bounds.endOfToday);
  afterTomorrowEnd.setDate(afterTomorrowEnd.getDate() + 2);
  if (d >= afterTomorrowStart && d <= afterTomorrowEnd) {
    return { bucket: 'day_after', label: `🗓️ 后天待办 (${d.getMonth() + 1}月${d.getDate()}日)`, subLabel: '后天', isDayAfter: true, order: 3 };
  }
  if (d >= bounds.startOfWeek && d <= bounds.endOfWeek) {
    return { bucket: 'this_week', label: `🗓️ 本周后续 (${d.getMonth() + 1}月${d.getDate()}日)`, subLabel: '本周', isThisWeek: true, order: 4 };
  }
  if (d >= bounds.startOfMonth && d <= bounds.endOfMonth) {
    return { bucket: 'this_month', label: `🗓️ 本月待办 (${d.getMonth() + 1}月${d.getDate()}日)`, subLabel: '本月', isThisMonth: true, order: 5 };
  }
  return { bucket: 'later', label: `🗓️ 远期规划 (${d.getMonth() + 1}月${d.getDate()}日)`, subLabel: '远期', isLater: true, order: 6 };
};

Zen.showToast = function showToast(msg, opts = {}) {
  const toast = document.getElementById('toast');
  if (!toast) return;
  const textEl = document.getElementById('toast-text');
  const actionEl = document.getElementById('toast-action');
  if (textEl) textEl.innerText = msg;

  if (actionEl) {
    if (opts.actionLabel && typeof opts.onAction === 'function') {
      actionEl.classList.remove('hidden');
      actionEl.innerText = opts.actionLabel;
      actionEl.onclick = (e) => {
        e.stopPropagation();
        opts.onAction();
        Zen.hideToast();
      };
    } else {
      actionEl.classList.add('hidden');
      actionEl.onclick = null;
    }
  }

  toast.classList.remove('opacity-0', 'translate-y-1.5');
  toast.classList.add('opacity-100', 'translate-y-0');
  clearTimeout(Zen._toastTimer);
  const duration = opts.duration || (opts.onAction ? 4200 : 1400);
  Zen._toastTimer = setTimeout(() => Zen.hideToast(), duration);
};

Zen.hideToast = function hideToast() {
  const toast = document.getElementById('toast');
  if (!toast) return;
  toast.classList.remove('opacity-100', 'translate-y-0');
  toast.classList.add('opacity-0', 'translate-y-1.5');
  const actionEl = document.getElementById('toast-action');
  if (actionEl) {
    actionEl.classList.add('hidden');
    actionEl.onclick = null;
  }
};

/** Simple undo stack for destructive actions */
Zen._undoStack = [];
Zen.pushUndo = function pushUndo(entry) {
  Zen._undoStack.push(entry);
  if (Zen._undoStack.length > 20) Zen._undoStack.shift();
};

Zen.runUndo = function runUndo() {
  const entry = Zen._undoStack.pop();
  if (!entry || typeof entry.restore !== 'function') {
    Zen.showToast('没有可撤销的操作');
    return false;
  }
  entry.restore();
  Zen.showToast(entry.message || '已撤销');
  return true;
};

Zen.uid = function uid(prefix = 'id') {
  return `${prefix}_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`;
};

Zen.getScrollPreserve = function getScrollPreserve(container) {
  const sc = container && container.querySelector
    ? container.querySelector('.zen-scroll')
    : document.querySelector('#zen-content-area .zen-scroll');
  return sc ? sc.scrollTop : 0;
};

Zen.restoreScroll = function restoreScroll(top, root) {
  requestAnimationFrame(() => {
    const sc = (root && root.querySelector)
      ? root.querySelector('.zen-scroll')
      : document.querySelector('#zen-content-area .zen-scroll');
    if (sc) sc.scrollTop = top || 0;
  });
};

Zen.requestNotifyPermission = async function requestNotifyPermission() {
  if (!('Notification' in window)) return false;
  if (Notification.permission === 'granted') return true;
  if (Notification.permission === 'denied') return false;
  try {
    const r = await Notification.requestPermission();
    return r === 'granted';
  } catch (e) {
    return false;
  }
};

Zen.notify = function notify(title, body) {
  if (!('Notification' in window) || Notification.permission !== 'granted') return;
  try {
    new Notification(title, { body, silent: false });
  } catch (e) { /* ignore */ }
};
