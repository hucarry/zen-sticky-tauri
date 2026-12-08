import { ref } from 'vue';

export type FormatType = 'bold' | 'italic' | 'underline' | 'wavy' | 'strike' | 'code';

const FORMAT_WRAPPERS: Record<FormatType, [string, string]> = {
  bold: ['**', '**'],
  italic: ['*', '*'],
  underline: ['++', '++'],
  wavy: ['~', '~'],
  strike: ['~~', '~~'],
  code: ['`', '`'],
};

export function useFormatting() {
  const hasActiveSelection = ref(false);
  let lastActiveInputEl: HTMLInputElement | HTMLTextAreaElement | null = null;
  let selectionRafId: number | null = null;

  function handleFocusIn(e: FocusEvent) {
    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) {
      lastActiveInputEl = target as HTMLInputElement | HTMLTextAreaElement;
    }
  }

  function handleSelectionChange() {
    // 1. 检查 DOM / contenteditable 选区
    const sel = window.getSelection();
    if (sel && !sel.isCollapsed) {
      const text = sel.toString();
      if (text && text.trim().length > 0) {
        hasActiveSelection.value = true;
        return;
      }
    }

    // 2. 检查当前聚焦的 input / textarea 选区
    const active = document.activeElement as HTMLElement | null;
    if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) {
      const input = active as HTMLInputElement | HTMLTextAreaElement;
      if (
        typeof input.selectionStart === 'number' &&
        typeof input.selectionEnd === 'number' &&
        input.selectionStart !== input.selectionEnd
      ) {
        hasActiveSelection.value = true;
        return;
      }
    }

    // 3. 检查最近一次聚焦的 input / textarea 选区
    if (lastActiveInputEl && document.body.contains(lastActiveInputEl)) {
      if (
        typeof lastActiveInputEl.selectionStart === 'number' &&
        typeof lastActiveInputEl.selectionEnd === 'number' &&
        lastActiveInputEl.selectionStart !== lastActiveInputEl.selectionEnd
      ) {
        hasActiveSelection.value = true;
        return;
      }
    }

    hasActiveSelection.value = false;
  }

  function scheduleSelectionChange() {
    if (selectionRafId !== null) return;
    selectionRafId = requestAnimationFrame(() => {
      selectionRafId = null;
      handleSelectionChange();
    });
  }

  function applyFormat(type: FormatType) {
    // 1. 优先检查当前是否有选中的页面文字（如直接在待办列表中框选文字）
    const sel = window.getSelection();
    if (sel && sel.rangeCount > 0 && !sel.isCollapsed) {
      const range = sel.getRangeAt(0);
      const ancestor = range.commonAncestorContainer;
      const editableContainer = (
        ancestor instanceof HTMLElement ? ancestor : ancestor.parentElement
      )?.closest('[contenteditable="true"]') as HTMLElement | null;

      if (editableContainer) {
        if (type === 'wavy') {
          const parentWavy = (sel.anchorNode?.parentElement?.closest('.wavy-underline') ||
            sel.focusNode?.parentElement?.closest('.wavy-underline')) as HTMLElement | null;

          if (parentWavy) {
            const text = parentWavy.textContent || '';
            parentWavy.replaceWith(document.createTextNode(text));
          } else {
            const u = document.createElement('u');
            u.className = 'wavy-underline';
            u.appendChild(range.extractContents());
            range.insertNode(u);
          }
        } else if (type === 'bold') {
          document.execCommand('bold');
        } else if (type === 'italic') {
          document.execCommand('italic');
        } else if (type === 'underline') {
          document.execCommand('underline');
        } else if (type === 'strike') {
          document.execCommand('strikeThrough');
        } else if (type === 'code') {
          const code = document.createElement('code');
          code.className = 'inline-code';
          code.appendChild(range.extractContents());
          range.insertNode(code);
        }

        // 触发 blur 使 TodoView 将更新后的 HTML 转换为 Markdown 并同步给后端
        editableContainer.dispatchEvent(new FocusEvent('blur', { bubbles: false }));
        return;
      }
    }

    // 2. 如果是在 input / textarea 中
    const [prefix, suffix] = FORMAT_WRAPPERS[type];
    let el = lastActiveInputEl;

    if (!el || !document.body.contains(el)) {
      const active = document.activeElement as HTMLElement | null;
      if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) {
        el = active as HTMLInputElement | HTMLTextAreaElement;
      } else {
        el = (document.querySelector('.todo-input-field') ||
          document.querySelector('.new-todo-input') ||
          document.querySelector('.memo-textarea') ||
          document.querySelector('.secret-textarea')) as
          HTMLInputElement | HTMLTextAreaElement | null;
      }
    }

    if (!el) return;

    el.focus();
    const start = el.selectionStart ?? 0;
    const end = el.selectionEnd ?? 0;
    const val = el.value;

    if (start !== end) {
      const selected = val.substring(start, end);
      let newVal: string;
      let newStart: number;
      let newEnd: number;

      if (
        selected.startsWith(prefix) &&
        selected.endsWith(suffix) &&
        selected.length >= prefix.length + suffix.length
      ) {
        const unwrapped = selected.slice(prefix.length, -suffix.length);
        newVal = val.substring(0, start) + unwrapped + val.substring(end);
        newStart = start;
        newEnd = start + unwrapped.length;
      } else {
        const wrapped = `${prefix}${selected}${suffix}`;
        newVal = val.substring(0, start) + wrapped + val.substring(end);
        newStart = start;
        newEnd = start + wrapped.length;
      }

      el.value = newVal;
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.setSelectionRange(newStart, newEnd);
    } else {
      const placeholder = '内容';
      const insertion = `${prefix}${placeholder}${suffix}`;
      const newVal = val.substring(0, start) + insertion + val.substring(end);
      el.value = newVal;
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.setSelectionRange(start + prefix.length, start + prefix.length + placeholder.length);
    }
  }

  function cleanupFormatting() {
    if (selectionRafId !== null) cancelAnimationFrame(selectionRafId);
  }

  return {
    hasActiveSelection,
    handleFocusIn,
    scheduleSelectionChange,
    applyFormat,
    cleanupFormatting,
  };
}
