/* Zen Sticky — todo list: seamless in-place edit, drag-sort, bespoke Zen time picker drawer, context, undo */
window.Zen = window.Zen || {};

Zen.Todo = (function () {
  let contextTargetTodoItem = null;
  let contextTargetTodoCat = null;
  let contextTargetTodoRow = null;
  let dragState = null;

  // Time picker drawer state
  let targetTimeItem = null;
  let targetTimeCat = null;
  let targetTimeCallback = null;
  let calYear = new Date().getFullYear();
  let calMonth = new Date().getMonth();
  let selectedDateStr = '';
  let selectedTimeStr = '18:00';

  function setFooterFmtLive(activeEl) {
    const bar = document.getElementById('zen-footer-fmt');
    if (!bar) return;
    if (activeEl) {
      Zen._activeTodoEditable = activeEl;
      bar.classList.add('is-live');
    } else if (!document.querySelector('.todo-item-text[contenteditable="true"]')) {
      Zen._activeTodoEditable = null;
      bar.classList.remove('is-live');
    }
  }

  function bindFooterFormatButtons() {
    if (Zen._footerFmtBound) return;
    Zen._footerFmtBound = true;
    const apply = (cmd) => {
      const activeEl = Zen._activeTodoEditable || document.querySelector('.todo-item-text[contenteditable="true"]');
      if (!activeEl) return;
      activeEl.focus();
      if (cmd === 'bold') document.execCommand('bold');
      else if (cmd === 'italic') document.execCommand('italic');
      else if (cmd === 'underline') document.execCommand('underline');
    };
    const bold = document.getElementById('ff-bold');
    const italic = document.getElementById('ff-italic');
    const underline = document.getElementById('ff-underline');
    const wavy = document.getElementById('ff-wavy');
    if (bold) bold.addEventListener('mousedown', (e) => { e.preventDefault(); apply('bold'); });
    if (italic) italic.addEventListener('mousedown', (e) => { e.preventDefault(); apply('italic'); });
    if (underline) underline.addEventListener('mousedown', (e) => { e.preventDefault(); apply('underline'); });
    if (wavy) wavy.addEventListener('mousedown', (e) => {
      e.preventDefault();
      const activeEl = Zen._activeTodoEditable || document.querySelector('.todo-item-text[contenteditable="true"]');
      if (!activeEl) return;
      activeEl.focus();
      const sel = window.getSelection();
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return;
      const range = sel.getRangeAt(0);
      const parentWavy = sel.anchorNode?.parentElement?.closest('.wavy-underline');
      if (parentWavy) {
        const text = parentWavy.textContent;
        parentWavy.replaceWith(document.createTextNode(text));
      } else {
        const u = document.createElement('u');
        u.className = 'wavy-underline';
        u.appendChild(range.extractContents());
        range.insertNode(u);
        sel.removeAllRanges();
      }
    });
  }

  /* ============================================================
     Bespoke Zen Time Picker Drawer (精致微型日历与快捷预设)
     ============================================================ */
  function renderMiniCalendar() {
    const label = document.getElementById('tp-cal-month-label');
    const grid = document.getElementById('tp-cal-days-grid');
    if (!label || !grid) return;

    label.textContent = `${calYear}年 ${calMonth + 1}月`;
    grid.innerHTML = '';

    const now = new Date();
    const todayYear = now.getFullYear();
    const todayMonth = now.getMonth();
    const todayDate = now.getDate();

    // First day of month: Mon=1 ... Sun=7 (Monday aligned)
    const firstDay = new Date(calYear, calMonth, 1).getDay();
    const startOffset = firstDay === 0 ? 6 : firstDay - 1;

    const daysInMonth = new Date(calYear, calMonth + 1, 0).getDate();
    const prevMonthDays = new Date(calYear, calMonth, 0).getDate();

    const pad = (n) => String(n).padStart(2, '0');

    // Previous month padding
    for (let i = startOffset - 1; i >= 0; i--) {
      const dayNum = prevMonthDays - i;
      const cell = document.createElement('div');
      cell.className = 'w-6 h-6 flex items-center justify-center text-slate-300 text-[8.5px] mx-auto select-none';
      cell.textContent = dayNum;
      grid.appendChild(cell);
    }

    // Days in current month
    for (let d = 1; d <= daysInMonth; d++) {
      const curDateIso = `${calYear}-${pad(calMonth + 1)}-${pad(d)}`;
      const isSelected = selectedDateStr === curDateIso;
      const isToday = calYear === todayYear && calMonth === todayMonth && d === todayDate;

      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `w-6 h-6 rounded-full flex items-center justify-center text-[9.5px] font-medium mx-auto transition-all cursor-pointer ${
        isSelected
          ? 'bg-purple-600 text-white font-bold shadow-xs scale-105'
          : isToday
            ? 'border border-purple-400 text-purple-700 font-bold bg-purple-50 hover:bg-purple-100'
            : 'text-slate-700 hover:bg-slate-200/80'
      }`;
      btn.textContent = d;
      btn.onclick = (e) => {
        e.stopPropagation();
        selectedDateStr = curDateIso;
        renderMiniCalendar();
      };
      grid.appendChild(btn);
    }

    // Next month padding (complete grid to multiple of 7)
    const totalCells = startOffset + daysInMonth;
    const remaining = (7 - (totalCells % 7)) % 7;
    for (let i = 1; i <= remaining; i++) {
      const cell = document.createElement('div');
      cell.className = 'w-6 h-6 flex items-center justify-center text-slate-300 text-[8.5px] mx-auto select-none';
      cell.textContent = i;
      grid.appendChild(cell);
    }
  }

  function openTimePickerDrawer(item, cat, callback) {
    bindTimePickerControls();
    targetTimeItem = item;
    targetTimeCat = cat;
    targetTimeCallback = callback || null;

    const title = document.getElementById('time-picker-title');
    if (title) {
      const desc = (item && item.text) ? String(item.text).replace(/\*\*|\*|~/g, '').slice(0, 10) : '待办事项';
      title.textContent = `设置【${desc}】到期时间`;
    }

    let initialDate = new Date();
    selectedTimeStr = '18:00';
    if (item && item.dueDatetime) {
      try {
        const d = new Date(item.dueDatetime);
        if (!isNaN(d.getTime())) {
          initialDate = d;
          const pad = (n) => String(n).padStart(2, '0');
          selectedDateStr = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
          selectedTimeStr = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
        }
      } catch (e) { /* ignore */ }
    } else {
      const pad = (n) => String(n).padStart(2, '0');
      selectedDateStr = `${initialDate.getFullYear()}-${pad(initialDate.getMonth() + 1)}-${pad(initialDate.getDate())}`;
    }

    calYear = initialDate.getFullYear();
    calMonth = initialDate.getMonth();

    const timeSel = document.getElementById('tp-time-select');
    if (timeSel) {
      const match = [...timeSel.options].some((o) => o.value === selectedTimeStr);
      if (!match) {
        const opt = document.createElement('option');
        opt.value = selectedTimeStr;
        opt.textContent = `${selectedTimeStr} (自定义)`;
        timeSel.appendChild(opt);
      }
      timeSel.value = selectedTimeStr;
    }

    renderMiniCalendar();
    Zen.Shell.openDrawer('time-picker-drawer');
  }

  function closeTimePickerDrawer() {
    const el = document.getElementById('time-picker-drawer');
    if (el) el.classList.remove('drawer-open');
    targetTimeItem = null;
    targetTimeCat = null;
    targetTimeCallback = null;
  }

  function bindTimePickerControls() {
    if (Zen._timePickerBound) return;
    Zen._timePickerBound = true;

    const btnClose = document.getElementById('btn-close-time-picker');
    if (btnClose) btnClose.onclick = (e) => { e.stopPropagation(); closeTimePickerDrawer(); };

    const btnPrev = document.getElementById('tp-cal-prev');
    const btnNext = document.getElementById('tp-cal-next');
    if (btnPrev) {
      btnPrev.onclick = (e) => {
        e.stopPropagation();
        calMonth--;
        if (calMonth < 0) { calMonth = 11; calYear--; }
        renderMiniCalendar();
      };
    }
    if (btnNext) {
      btnNext.onclick = (e) => {
        e.stopPropagation();
        calMonth++;
        if (calMonth > 11) { calMonth = 0; calYear++; }
        renderMiniCalendar();
      };
    }

    const timeSel = document.getElementById('tp-time-select');
    if (timeSel) {
      timeSel.onchange = (e) => {
        selectedTimeStr = e.target.value;
      };
    }

    const applyDate = (isoStr, label) => {
      if (targetTimeItem) targetTimeItem.dueDatetime = isoStr;
      if (typeof targetTimeCallback === 'function') targetTimeCallback(isoStr);
      Zen.save();
      if (targetTimeCat) {
        const container = document.getElementById('zen-content-area');
        Zen.renderContent(targetTimeCat, { scrollTop: Zen.getScrollPreserve(container) });
      }
      closeTimePickerDrawer();
      Zen.showToast(isoStr ? `已设置时间：${label || Zen.formatSmartDateTime(isoStr)}` : '已清除时间');
      Zen.scheduleDueChecks();
    };

    // Preset buttons
    document.querySelectorAll('.tp-preset-btn').forEach((btn) => {
      btn.onclick = (e) => {
        e.stopPropagation();
        const p = btn.dataset.preset;
        const now = new Date();
        const dayOfWeek = now.getDay();
        const diffToFriday = dayOfWeek <= 5 ? 5 - dayOfWeek : 5 + 7 - dayOfWeek;
        const diffToMonday = dayOfWeek === 0 ? 1 : 8 - dayOfWeek;
        const diffToSaturday = dayOfWeek === 6 ? 0 : (6 - dayOfWeek + 7) % 7;

        let iso = '';
        if (p === 'today_eve') iso = Zen.getIsoDatetime(0, 18, 0);
        else if (p === 'tmr_morn') iso = Zen.getIsoDatetime(1, 9, 0);
        else if (p === 'tmr_eve') iso = Zen.getIsoDatetime(1, 18, 0);
        else if (p === 'friday_eve') iso = Zen.getIsoDatetime(diffToFriday, 18, 0);
        else if (p === 'next_mon') iso = Zen.getIsoDatetime(diffToMonday, 9, 0);
        else if (p === 'weekend') iso = Zen.getIsoDatetime(diffToSaturday, 10, 0);

        applyDate(iso, btn.textContent.trim());
      };
    });

    const btnClear = document.getElementById('tp-btn-clear');
    if (btnClear) {
      btnClear.onclick = (e) => {
        e.stopPropagation();
        applyDate('', '无时间');
      };
    }

    const btnConfirm = document.getElementById('tp-btn-confirm');
    if (btnConfirm) {
      btnConfirm.onclick = (e) => {
        e.stopPropagation();
        const finalIso = selectedDateStr ? `${selectedDateStr}T${selectedTimeStr || '18:00'}` : '';
        applyDate(finalIso);
      };
    }
  }

  /* ============================================================
     Seamless In-Place Text Editing (双击无感编辑)
     ============================================================ */
  function makeTextSeamlessEditable(textSpan, item, row, cat, isNew = false) {
    if (textSpan.isContentEditable) return;

    // 禁用行拖拽，避免拖选文字时触发 HTML5 drag
    row.draggable = false;
    row.classList.remove('cursor-grab', 'active:cursor-grabbing');
    row.classList.add('is-editing-row');

    // 展开所有内容（编辑时不截断）
    textSpan.classList.remove('todo-text-clamp');
    textSpan.contentEditable = 'true';
    textSpan.setAttribute('role', 'textbox');
    textSpan.setAttribute('aria-multiline', 'false');

    setFooterFmtLive(textSpan);

    // 聚焦并将光标置于末尾（新建模式）或自然点击位置
    if (isNew || document.activeElement !== textSpan) {
      Zen.placeCaretAtEnd(textSpan);
    }

    const originalRaw = item ? (item.text || '') : '';
    const originalHtml = textSpan.innerHTML;
    let isHandled = false;

    const finish = (save) => {
      if (isHandled) return;
      isHandled = true;

      textSpan.contentEditable = 'false';
      textSpan.removeAttribute('role');
      textSpan.removeAttribute('aria-multiline');
      textSpan.classList.add('todo-text-clamp');
      row.classList.remove('is-editing-row');
      row.draggable = true;
      row.classList.add('cursor-grab');

      setFooterFmtLive(null);

      if (save) {
        const rawVal = Zen.domToTodoText(textSpan);
        if (rawVal) {
          if (isNew) {
            const newItem = {
              id: Zen.uid('td'),
              text: rawVal,
              dueDatetime: (item && item.dueDatetime) || Zen.getTodayIso(),
              completed: false,
              sortOrder: cat.todoItems.length
            };
            cat.todoItems.push(newItem);
            Zen.save();
            Zen.renderContent(cat);
            Zen.showToast('已添加待办');
            Zen.scheduleDueChecks();
          } else {
            if (rawVal !== originalRaw) {
              item.text = rawVal;
              Zen.save();
              textSpan.innerHTML = Zen.formatTodoText(rawVal);
              textSpan.title = rawVal;
              Zen.showToast('已更新');
            } else {
              textSpan.innerHTML = Zen.formatTodoText(originalRaw);
            }
          }
        } else {
          // 文字为空
          if (isNew) {
            row.remove();
          } else {
            // 删除或还原
            deleteTodoItem(item, cat);
            const container = document.getElementById('zen-content-area');
            Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve(container) });
          }
        }
      } else {
        // 取消
        if (isNew) {
          row.remove();
        } else {
          textSpan.innerHTML = originalHtml;
        }
      }
    };

    textSpan.onkeydown = (e) => {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        finish(true);
        if (isNew) {
          // 连续无感新建下一个待办
          setTimeout(() => {
            const listScroll = document.querySelector('#zen-content-area .zen-scroll');
            if (listScroll) showNewTodoCard(listScroll, cat);
          }, 40);
        }
        return;
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        finish(false);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'b') {
        e.preventDefault();
        document.execCommand('bold');
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'i') {
        e.preventDefault();
        document.execCommand('italic');
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'u') {
        e.preventDefault();
        document.execCommand('underline');
        return;
      }
    };

    textSpan.onblur = () => {
      setTimeout(() => {
        if (!textSpan.isContentEditable) return;
        if (document.activeElement !== textSpan && !document.activeElement?.closest('#zen-footer-fmt')) {
          finish(true);
        }
      }, 120);
    };
  }

  function openTodoContextMenu(item, row, cat) {
    contextTargetTodoItem = item;
    contextTargetTodoCat = cat;
    contextTargetTodoRow = row;
    const textDisp = document.getElementById('ctx-todo-text-display');
    const pinLabel = document.getElementById('ctx-todo-pin-label');
    if (textDisp) textDisp.innerText = item.text || '待办事项';
    if (pinLabel) pinLabel.innerText = '移至最前';
    Zen.Shell.openDrawer('todo-context-menu');
  }

  function closeTodoContextMenu() {
    const el = document.getElementById('todo-context-menu');
    if (el) el.classList.remove('drawer-open');
  }

  function deleteTodoItem(item, cat, { silent } = {}) {
    const idx = cat.todoItems.indexOf(item);
    if (idx < 0) return;
    const snapshot = JSON.parse(JSON.stringify(item));
    const snapIdx = idx;
    cat.todoItems.splice(idx, 1);
    Zen.save();
    Zen.pushUndo({
      message: '已恢复待办',
      restore: () => {
        cat.todoItems.splice(snapIdx, 0, snapshot);
        Zen.save();
        if (Zen.state.activeCatId === cat.id) Zen.renderContent(cat);
        else if (Zen.state.categories.some((c) => c.type === 'timeline' && c.id === Zen.state.activeCatId)) {
          Zen.renderContent(Zen.state.categories.find((c) => c.id === Zen.state.activeCatId));
        }
      }
    });
    if (!silent) {
      Zen.showToast('已删除待办', {
        actionLabel: '撤销',
        onAction: () => Zen.runUndo(),
        duration: 4200
      });
    }
  }

  function bindContextHandlers() {
    bindFooterFormatButtons();
    bindTimePickerControls();

    const btnClose = document.getElementById('btn-close-todo-ctx-drawer');
    if (btnClose) btnClose.onclick = (e) => { e.stopPropagation(); closeTodoContextMenu(); };

    const btnPin = document.getElementById('ctx-todo-pin');
    if (btnPin) {
      btnPin.onclick = () => {
        if (contextTargetTodoItem && contextTargetTodoCat) {
          const pending = contextTargetTodoCat.todoItems.filter((i) => !i.completed);
          const completed = contextTargetTodoCat.todoItems.filter((i) => i.completed);
          const idx = pending.indexOf(contextTargetTodoItem);
          if (idx > -1) {
            const [item] = pending.splice(idx, 1);
            pending.unshift(item);
            pending.forEach((it, i) => { it.sortOrder = i; });
            contextTargetTodoCat.todoItems = pending.concat(completed);
            Zen.save();
            Zen.renderContent(contextTargetTodoCat);
            Zen.showToast('已移至最前');
          }
        }
        closeTodoContextMenu();
      };
    }
    const btnEdit = document.getElementById('ctx-todo-edit');
    if (btnEdit) {
      btnEdit.onclick = () => {
        const item = contextTargetTodoItem;
        const row = contextTargetTodoRow;
        const cat = contextTargetTodoCat;
        closeTodoContextMenu();
        if (item && row && cat) {
          const textSpan = row.querySelector('.todo-item-text');
          if (textSpan) makeTextSeamlessEditable(textSpan, item, row, cat, false);
        }
      };
    }
    const btnAddSub = document.getElementById('ctx-todo-add-subtask');
    if (btnAddSub) {
      btnAddSub.onclick = () => {
        const item = contextTargetTodoItem;
        const cat = contextTargetTodoCat;
        closeTodoContextMenu();
        if (item && cat) {
          const container = document.getElementById('zen-content-area');
          addSubtask(item, '', cat, container, true);
        }
      };
    }
    const btnDel = document.getElementById('ctx-todo-delete');
    if (btnDel) {
      btnDel.onclick = () => {
        if (contextTargetTodoItem && contextTargetTodoCat) {
          deleteTodoItem(contextTargetTodoItem, contextTargetTodoCat);
          Zen.renderContent(contextTargetTodoCat);
        }
        closeTodoContextMenu();
      };
    }
  }

  /* ============================================================
     Subtasks Helpers (子任务拆解核心逻辑与极速回车录入)
     ============================================================ */
  function ensureSubtasks(item) {
    if (!Array.isArray(item.subtasks)) item.subtasks = [];
    return item.subtasks;
  }

  function getSubtaskStats(item) {
    const list = item.subtasks || [];
    const done = list.filter((s) => s.completed).length;
    return { done, total: list.length, allDone: list.length > 0 && done === list.length };
  }

  function toggleSubtask(item, subtask, cat, container) {
    subtask.completed = !subtask.completed;
    Zen.save();
    const st = Zen.getScrollPreserve(container);
    Zen.renderContent(cat, { scrollTop: st });
  }

  function deleteSubtask(item, subtaskId, cat, container) {
    if (!item.subtasks) return;
    const idx = item.subtasks.findIndex((s) => s.id === subtaskId);
    if (idx < 0) return;
    const removed = item.subtasks.splice(idx, 1)[0];
    Zen.save();
    Zen.pushUndo({
      message: '已恢复子任务',
      restore: () => {
        ensureSubtasks(item).splice(idx, 0, removed);
        Zen.save();
        Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve(container) });
      }
    });
    Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve(container) });
    Zen.showToast('已删除子任务', {
      actionLabel: '撤销',
      onAction: () => Zen.runUndo(),
      duration: 3500
    });
  }

  function addSubtask(item, text, cat, container, autoFocusNext = false) {
    ensureSubtasks(item);
    item.isSubtasksCollapsed = false;
    const newSt = {
      id: Zen.uid('st'),
      text: text || '',
      completed: false
    };
    item.subtasks.push(newSt);
    Zen.save();
    const st = Zen.getScrollPreserve(container);
    Zen.renderContent(cat, { scrollTop: st });
    if (autoFocusNext) {
      setTimeout(() => {
        const input = container.querySelector(`[data-subtask-id="${newSt.id}"] .subtask-text-input`);
        if (input) {
          input.focus();
          input.select();
        }
      }, 50);
    }
  }

  function renderSubtasksSection(item, cat, container) {
    const subtasks = item.subtasks || [];
    if (subtasks.length === 0) return null;

    const wrap = document.createElement('div');
    wrap.className = 'subtask-list-container zen-fade';
    if (item.isSubtasksCollapsed) {
      wrap.classList.add('hidden');
      return wrap;
    }

    subtasks.forEach((st) => {
      const row = document.createElement('div');
      row.className = 'subtask-row group/st select-none py-0.5';
      row.dataset.subtaskId = st.id;

      const check = document.createElement('div');
      check.className = `subtask-check ${st.completed ? 'is-checked' : ''}`;
      check.title = st.completed ? '撤销完成' : '标记完成';
      if (st.completed) {
        check.innerHTML = `<svg style="width: 7px; height: 7px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.5"><polyline points="20 6 9 17 4 12"/></svg>`;
      }
      check.onclick = (e) => {
        e.stopPropagation();
        toggleSubtask(item, st, cat, container);
      };

      const textIn = document.createElement('input');
      textIn.type = 'text';
      textIn.className = `subtask-text-input flex-1 min-w-0 bg-transparent text-[10.5px] border-none outline-none px-1 py-0 leading-tight ${
        st.completed ? 'line-through text-slate-400 font-normal' : 'text-slate-700 font-medium'
      }`;
      textIn.value = st.text || '';
      textIn.placeholder = '输入子任务…';

      textIn.onchange = () => {
        st.text = textIn.value.trim();
        Zen.save();
      };
      textIn.onkeydown = (e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          st.text = textIn.value.trim();
          Zen.save();
          addSubtask(item, '', cat, container, true);
        } else if (e.key === 'Backspace' && textIn.value === '') {
          e.preventDefault();
          deleteSubtask(item, st.id, cat, container);
        } else if (e.key === 'Escape') {
          textIn.blur();
        }
      };

      const delBtn = document.createElement('button');
      delBtn.type = 'button';
      delBtn.className = 'opacity-0 group-hover/st:opacity-100 text-slate-400 hover:text-rose-500 text-[10px] px-1 transition-opacity flex-shrink-0 cursor-pointer';
      delBtn.innerHTML = '&times;';
      delBtn.title = '删除子任务';
      delBtn.onclick = (e) => {
        e.stopPropagation();
        deleteSubtask(item, st.id, cat, container);
      };

      row.appendChild(check);
      row.appendChild(textIn);
      row.appendChild(delBtn);
      wrap.appendChild(row);
    });

    const addRow = document.createElement('div');
    addRow.className = 'pt-0.5 flex items-center';
    addRow.innerHTML = `
      <button type="button" class="btn-add-subtask-quick">
        <span>+</span><span>添加子任务</span>
      </button>`;
    addRow.querySelector('.btn-add-subtask-quick').onclick = (e) => {
      e.stopPropagation();
      addSubtask(item, '', cat, container, true);
    };
    wrap.appendChild(addRow);

    return wrap;
  }

  function reorderPending(cat, fromId, toId) {
    if (!fromId || !toId || fromId === toId) return;
    const pending = cat.todoItems.filter((i) => !i.completed);
    const fromIdx = pending.findIndex((i) => i.id === fromId);
    const toIdx = pending.findIndex((i) => i.id === toId);
    if (fromIdx < 0 || toIdx < 0) return;
    const [moved] = pending.splice(fromIdx, 1);
    pending.splice(toIdx, 0, moved);
    pending.forEach((it, i) => { it.sortOrder = i; });
    const completed = cat.todoItems.filter((i) => i.completed);
    cat.todoItems = pending.concat(completed);
    Zen.save();
  }

  function makeDraggableRow(row, item, cat) {
    row.draggable = true;
    row.dataset.todoId = item.id;
    row.classList.add('todo-draggable');

    row.addEventListener('dragstart', (e) => {
      if (e.target.closest('button') || e.target.closest('input') || row.querySelector('.todo-item-text[contenteditable="true"]')) {
        e.preventDefault();
        return;
      }
      dragState = { id: item.id, catId: cat.id };
      row.classList.add('opacity-50', 'ring-1', 'ring-purple-400');
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', item.id);
    });
    row.addEventListener('dragend', () => {
      row.classList.remove('opacity-50', 'ring-1', 'ring-purple-400');
      dragState = null;
      document.querySelectorAll('.todo-drop-target').forEach((el) => el.classList.remove('todo-drop-target'));
    });
    row.addEventListener('dragover', (e) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      row.classList.add('todo-drop-target');
    });
    row.addEventListener('dragleave', () => row.classList.remove('todo-drop-target'));
    row.addEventListener('drop', (e) => {
      e.preventDefault();
      row.classList.remove('todo-drop-target');
      const fromId = (dragState && dragState.id) || e.dataTransfer.getData('text/plain');
      const container = document.getElementById('zen-content-area');
      const scrollTop = Zen.getScrollPreserve(container);
      reorderPending(cat, fromId, item.id);
      Zen.renderContent(cat, { scrollTop });
      Zen.showToast('已调整排序');
    });
  }

  /**
   * 新建待办行：与正常待办行完全一致，仅文字处于聚焦可输入状态，无文本框边框
   */
  function showNewTodoCard(container, cat) {
    const existing = document.getElementById('new-todo-inline-row');
    if (existing) {
      const textSpan = existing.querySelector('.todo-item-text');
      if (textSpan) Zen.placeCaretAtEnd(textSpan);
      return;
    }

    const pseudoItem = { dueDatetime: Zen.getTodayIso() };
    const row = document.createElement('div');
    row.id = 'new-todo-inline-row';
    row.className = 'flex flex-col py-1.5 px-1 border-b border-slate-200/90 select-none zen-fade';
    row.innerHTML = `
      <div class="flex items-start justify-between gap-1 todo-view-row">
        <div class="flex items-start gap-1.5 flex-1 min-w-0 pt-0.5">
          <span class="todo-grip text-slate-300 text-[10px] mr-0.5 opacity-0 flex-shrink-0">⋮⋮</span>
          <div class="btn-check rounded-full border border-slate-300 flex items-center justify-center flex-shrink-0 bg-white mt-0.5 opacity-50" style="width: 13px; height: 13px; min-width: 13px;"></div>
          <div class="flex-1 min-w-0 flex flex-col">
            <span class="todo-item-text text-[11.5px] text-slate-800 font-medium select-text flex-1 leading-snug" data-placeholder="输入待办事项…"></span>
            <div class="flex items-center gap-1 text-[8px] font-mono leading-none pt-0.5 select-none">
              <button type="button" class="btn-new-time-chip flex items-center gap-0.5 text-purple-600/70 hover:text-purple-700 transition-colors cursor-pointer" title="点击设置时间">
                <span class="text-[7.5px] opacity-75">🕒</span>
                <span class="new-time-label">今日 18:00</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    `;

    const listScroll = container.querySelector?.('.zen-scroll') || container;
    const pendingSection = listScroll.querySelector('.pending-section') || listScroll.firstElementChild || listScroll;
    pendingSection.appendChild(row);

    const textSpan = row.querySelector('.todo-item-text');
    const timeBtn = row.querySelector('.btn-new-time-chip');
    const timeLabel = row.querySelector('.new-time-label');

    if (timeBtn) {
      timeBtn.onclick = (e) => {
        e.stopPropagation();
        openTimePickerDrawer(pseudoItem, cat, (iso) => {
          pseudoItem.dueDatetime = iso;
          if (timeLabel) timeLabel.textContent = iso ? Zen.formatSmartDateTime(iso) : '待定';
          textSpan.focus();
        });
      };
    }

    makeTextSeamlessEditable(textSpan, pseudoItem, row, cat, true);
  }

  function renderTodo(container, cat, opts = {}) {
    setFooterFmtLive(null);

    const allItems = cat.todoItems || [];
    const pendingItems = allItems.filter((i) => !i.completed);
    const completedItems = allItems.filter((i) => i.completed);

    pendingItems.sort((a, b) => (a.sortOrder || 0) - (b.sortOrder || 0));

    if (cat.isCompletedCollapsed === undefined) cat.isCompletedCollapsed = false;
    Zen.Shell.setFooterStats(`☑️ ${completedItems.length}/${allItems.length} 完成 · 拖拽排序 · 双击编辑`);

    const wrap = document.createElement('div');
    wrap.className = 'flex-1 flex flex-col px-2.5 pt-1.5 pb-0.5 overflow-hidden relative cursor-default';
    const listScroll = document.createElement('div');
    listScroll.className = 'flex-1 overflow-y-auto zen-scroll flex flex-col pr-0.5 min-h-full';
    listScroll.setAttribute('role', 'list');
    listScroll.setAttribute('aria-label', '待办列表');

    const pendingSection = document.createElement('div');
    pendingSection.className = 'pending-section flex flex-col gap-1';

    if (pendingItems.length === 0 && completedItems.length === 0) {
      pendingSection.innerHTML = `
        <div class="py-14 text-center text-slate-400 text-[11px] cursor-pointer flex flex-col items-center justify-center gap-1 hover:text-slate-600 transition-colors" title="双击添加待办">
          <span class="text-lg">☑️</span>
          <span class="font-medium">暂无待办事项</span>
          <span class="text-[9px] text-purple-600 bg-purple-50 px-1.5 py-0.5 rounded font-semibold whitespace-nowrap">双击空白区域添加</span>
        </div>`;
    } else if (pendingItems.length === 0) {
      pendingSection.innerHTML = `
        <div class="py-4 text-center text-slate-400 text-[10.5px] cursor-pointer flex flex-col items-center justify-center gap-0.5">
          <span class="text-sm">🎉</span>
          <span class="font-medium text-slate-600">全部待办已搞定！</span>
          <span class="text-[9px] text-purple-600 bg-purple-50 px-1.5 py-0.5 rounded font-semibold whitespace-nowrap">双击空白新建</span>
        </div>`;
    } else {
      pendingItems.forEach((item) => {
        const row = document.createElement('div');
        row.className = 'flex flex-col py-1.5 px-1 border-b border-slate-200/90 hover:bg-black/[0.02] group transition-all select-none cursor-grab active:cursor-grabbing';
        row.setAttribute('role', 'listitem');
        row.setAttribute('tabindex', '0');
        row.setAttribute('title', '拖拽排序 · 双击编辑文字 · 右键更多 · Delete 删除');

        const subtaskStats = getSubtaskStats(item);
        let subtaskBadgeHtml = '';
        if (subtaskStats.total > 0) {
          subtaskBadgeHtml = `
            <button type="button" class="subtask-progress-badge ${subtaskStats.allDone ? 'all-done' : ''}" title="点击${item.isSubtasksCollapsed ? '展开' : '折叠'}子任务 (${subtaskStats.done}/${subtaskStats.total})">
              <span>${subtaskStats.allDone ? '✓' : '☷'}</span>
              <span>${subtaskStats.done}/${subtaskStats.total}</span>
            </button>`;
        }

        const addSubtaskQuickBtn = subtaskStats.total === 0 ? `
          <button type="button" class="btn-add-subtask-trigger text-[8px] text-slate-300 hover:text-purple-600 transition-colors opacity-0 group-hover:opacity-100 cursor-pointer flex items-center gap-0.5" title="拆解为子任务">
            <span>+ 拆解</span>
          </button>` : '';

        let timeBadgeBottom = '';
        if (item.dueDatetime) {
          const displayTime = Zen.formatSmartDateTime(item.dueDatetime);
          const overdue = Zen.isOverdue(item.dueDatetime);
          timeBadgeBottom = `
            <button type="button" class="btn-time-chip flex items-center gap-0.5 ${
              overdue ? 'text-rose-500 font-bold hover:text-rose-700' : 'text-slate-400/80 hover:text-purple-600'
            } transition-colors cursor-pointer" title="点击修改到期时间">
              <span class="text-[7.5px] opacity-75">${overdue ? '🔴' : '🕒'}</span>
              <span class="truncate">${Zen.escapeHtml(displayTime)}</span>
            </button>`;
        } else {
          timeBadgeBottom = `
            <button type="button" class="btn-time-chip flex items-center gap-0.5 text-slate-300 hover:text-purple-600 transition-colors opacity-0 group-hover:opacity-100 cursor-pointer" title="点击添加时间">
              <span class="text-[7.5px] opacity-75">🕒+</span>
              <span>设置时间</span>
            </button>`;
        }

        const grip = `<span class="todo-grip text-slate-300 text-[10px] mr-0.5 opacity-0 group-hover:opacity-100 flex-shrink-0" aria-hidden="true">⋮⋮</span>`;

        row.innerHTML = `
          <div class="flex items-start justify-between gap-1.5 todo-view-row">
            <div class="flex items-start gap-1.5 flex-1 min-w-0 pt-0.5">
              ${grip}
              <div class="btn-check rounded-full border border-slate-400 flex items-center justify-center cursor-pointer transition-colors flex-shrink-0 hover:border-purple-600 bg-white mt-0.5" style="width: 13px; height: 13px; min-width: 13px;" title="标记完成" role="checkbox" aria-checked="false" tabindex="0"></div>
              <div class="flex-1 min-w-0 flex flex-col">
                <span class="todo-item-text text-[11.5px] text-slate-800 font-medium todo-text-clamp select-text flex-1 leading-snug break-words" title="${Zen.escapeHtml(item.text)}" data-placeholder="输入待办…">${Zen.formatTodoText(item.text)}</span>
                <div class="flex items-center gap-1.5 text-[8.5px] font-mono leading-none pt-1 select-none flex-wrap">
                  ${timeBadgeBottom}
                  ${subtaskBadgeHtml}
                  ${addSubtaskQuickBtn}
                </div>
              </div>
            </div>
            <div class="flex items-center gap-0.5 flex-shrink-0 pt-0.5 todo-row-actions">
              <button class="btn-del-td opacity-0 group-hover:opacity-100 text-slate-400 hover:text-rose-500 text-[11px] px-0.5 transition-opacity flex-shrink-0" title="删除" aria-label="删除">&times;</button>
            </div>
          </div>`;

        const scrollAndRender = () => {
          const st = Zen.getScrollPreserve(container);
          Zen.renderContent(cat, { scrollTop: st });
        };

        const subtasksEl = renderSubtasksSection(item, cat, container);
        if (subtasksEl) {
          row.appendChild(subtasksEl);
        }

        const progBadge = row.querySelector('.subtask-progress-badge');
        if (progBadge) {
          progBadge.onclick = (e) => {
            e.stopPropagation();
            item.isSubtasksCollapsed = !item.isSubtasksCollapsed;
            Zen.save();
            scrollAndRender();
          };
        }

        const addSubTrigger = row.querySelector('.btn-add-subtask-trigger');
        if (addSubTrigger) {
          addSubTrigger.onclick = (e) => {
            e.stopPropagation();
            addSubtask(item, '', cat, container, true);
          };
        }

        const timeBtn = row.querySelector('.btn-time-chip');
        if (timeBtn) {
          timeBtn.onclick = (e) => {
            e.stopPropagation();
            openTimePickerDrawer(item, cat);
          };
        }

        row.querySelector('.btn-check').onclick = (e) => {
          e.stopPropagation();
          item.completed = true;
          if (item.subtasks && item.subtasks.length > 0) {
            item.subtasks.forEach((s) => { s.completed = true; });
          }
          Zen.save();
          scrollAndRender();
          Zen.showToast('已完成 1 项待办');
        };
        row.querySelector('.btn-check').onkeydown = (e) => {
          if (e.key === ' ' || e.key === 'Enter') {
            e.preventDefault();
            row.querySelector('.btn-check').click();
          }
        };
        row.querySelector('.btn-del-td').onclick = (e) => {
          e.stopPropagation();
          deleteTodoItem(item, cat);
          scrollAndRender();
        };

        const textSpan = row.querySelector('.todo-item-text');

        // 双击无感编辑
        row.ondblclick = (e) => {
          if (e.target.closest('.btn-check') || e.target.closest('.btn-del-td') || e.target.closest('.btn-time-chip') || e.target.closest('.subtask-list-container') || e.target.closest('.subtask-progress-badge') || e.target.closest('.btn-add-subtask-trigger')) return;
          e.stopPropagation();
          makeTextSeamlessEditable(textSpan, item, row, cat, false);
        };

        row.oncontextmenu = (e) => {
          e.preventDefault();
          e.stopPropagation();
          openTodoContextMenu(item, row, cat);
        };

        row.onkeydown = (e) => {
          if (textSpan.isContentEditable) return;
          if (e.key === 'Delete' || e.key === 'Backspace') {
            if (document.activeElement === row) {
              e.preventDefault();
              deleteTodoItem(item, cat);
              scrollAndRender();
            }
          }
          if (e.key === 'Enter' && !e.ctrlKey) {
            e.preventDefault();
            makeTextSeamlessEditable(textSpan, item, row, cat, false);
          }
        };

        makeDraggableRow(row, item, cat);
        pendingSection.appendChild(row);
      });
    }
    listScroll.appendChild(pendingSection);

    const bottomBlankHint = document.createElement('div');
    bottomBlankHint.className = 'py-2 text-center text-[9.5px] text-slate-400 hover:text-purple-600 transition-colors cursor-pointer select-none';
    bottomBlankHint.innerHTML = '+ 双击空白区域添加待办';
    bottomBlankHint.onclick = (e) => { e.stopPropagation(); showNewTodoCard(listScroll, cat); };
    listScroll.appendChild(bottomBlankHint);

    if (completedItems.length > 0) {
      const completedSection = document.createElement('div');
      completedSection.className = 'mt-auto pt-1 border-t border-black/[0.05] flex flex-col gap-0.5 pb-0';
      const isCollapsed = !!cat.isCompletedCollapsed;
      const headerToggle = document.createElement('div');
      headerToggle.className = 'h-5 flex items-center justify-between px-1 text-[10px] font-medium text-slate-400 hover:text-slate-700 cursor-pointer select-none rounded hover:bg-black/[0.03] transition-colors group';
      headerToggle.innerHTML = `
        <div class="flex items-center gap-1.5 flex-shrink-0 btn-toggle-completed-expand">
          <svg style="width: 12px; height: 12px;" class="text-slate-400 flex-shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><polyline points="20 6 9 17 4 12"></polyline></svg>
          <span class="tracking-tight whitespace-nowrap">已完成 (${completedItems.length})</span>
        </div>
        <div class="flex items-center gap-1 flex-shrink-0">
          <button type="button" class="btn-clear-completed text-[8.5px] text-rose-500 hover:text-rose-700 hover:bg-rose-50 px-1 py-0.2 rounded border border-rose-200 opacity-0 group-hover:opacity-100 transition-all font-medium">清空已完成</button>
          <div class="p-0.5 rounded group-hover:bg-black/5 flex-shrink-0 btn-toggle-completed-expand">
            <svg style="width: 12px; height: 12px;" class="text-slate-400 transform transition-transform ${isCollapsed ? '-rotate-90' : ''}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><polyline points="6 9 12 15 18 9"></polyline></svg>
          </div>
        </div>`;
      headerToggle.querySelectorAll('.btn-toggle-completed-expand').forEach((el) => {
        el.onclick = (e) => {
          e.stopPropagation();
          cat.isCompletedCollapsed = !cat.isCompletedCollapsed;
          Zen.save();
          Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve(container) });
        };
      });
      const btnClear = headerToggle.querySelector('.btn-clear-completed');
      if (btnClear) {
        btnClear.onclick = (e) => {
          e.stopPropagation();
          const removed = cat.todoItems.filter((i) => i.completed);
          const keep = cat.todoItems.filter((i) => !i.completed);
          cat.todoItems = keep;
          Zen.save();
          Zen.pushUndo({
            message: '已恢复已完成事项',
            restore: () => {
              cat.todoItems = keep.concat(removed);
              Zen.save();
              Zen.renderContent(cat);
            }
          });
          Zen.renderContent(cat);
          Zen.showToast(`已清空 ${removed.length} 项`, {
            actionLabel: '撤销',
            onAction: () => Zen.runUndo(),
            duration: 4200
          });
        };
      }
      completedSection.appendChild(headerToggle);

      if (!cat.isCompletedCollapsed) {
        const completedList = document.createElement('div');
        completedList.className = 'flex flex-col pl-0.5';
        completedItems.forEach((item) => {
          const row = document.createElement('div');
          row.className = 'flex flex-col py-1 px-1 border-b border-slate-200/70 hover:bg-black/[0.02] group transition-all select-none opacity-55';
          let completedTimeHtml = '';
          if (item.dueDatetime) {
            completedTimeHtml = `<span class="text-[8px] font-mono text-slate-400/80 select-none pt-0.5 leading-none">🕒 ${Zen.escapeHtml(Zen.formatSmartDateTime(item.dueDatetime))}</span>`;
          }
          row.innerHTML = `
            <div class="flex items-start justify-between gap-1">
              <div class="flex items-start gap-1.5 flex-1 min-w-0 pt-0.5">
                <div class="btn-uncheck rounded-full border border-purple-600 bg-purple-600 text-white flex items-center justify-center cursor-pointer hover:scale-110 flex-shrink-0 mt-0.5" style="width: 13px; height: 13px; min-width: 13px;" title="撤销完成" role="checkbox" aria-checked="true" tabindex="0">
                  <svg style="width: 8px; height: 8px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.5"><polyline points="20 6 9 17 4 12"/></svg>
                </div>
                <div class="flex-1 min-w-0 flex flex-col">
                  <span class="text-[11.5px] text-slate-500 font-normal todo-text-clamp line-through select-text flex-1 leading-snug">${Zen.formatTodoText(item.text)}</span>
                  ${completedTimeHtml}
                </div>
              </div>
              <div class="flex items-center gap-0.5 flex-shrink-0 pt-0.5">
                <button class="btn-del-td opacity-0 group-hover:opacity-100 text-slate-400 hover:text-rose-500 text-[11px] px-0.5" aria-label="删除">&times;</button>
              </div>
            </div>`;
          row.querySelector('.btn-uncheck').onclick = (e) => {
            e.stopPropagation();
            item.completed = false;
            Zen.save();
            Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve(container) });
            Zen.showToast('已撤销完成');
          };
          row.querySelector('.btn-del-td').onclick = (e) => {
            e.stopPropagation();
            deleteTodoItem(item, cat);
            Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve(container) });
          };
          row.oncontextmenu = (e) => {
            e.preventDefault();
            e.stopPropagation();
            openTodoContextMenu(item, row, cat);
          };
          completedList.appendChild(row);
        });
        completedSection.appendChild(completedList);
      }
      listScroll.appendChild(completedSection);
    } else {
      bottomBlankHint.classList.add('mt-auto');
    }

    listScroll.ondblclick = (e) => {
      if (e.target.closest('.todo-view-row') || e.target.closest('input') || e.target.closest('#new-todo-inline-row')) return;
      showNewTodoCard(listScroll, cat);
    };
    wrap.ondblclick = (e) => {
      if (e.target.closest('.zen-scroll') || e.target.closest('input')) return;
      showNewTodoCard(listScroll, cat);
    };

    wrap.appendChild(listScroll);
    container.appendChild(wrap);

    if (typeof opts.scrollTop === 'number') {
      Zen.restoreScroll(opts.scrollTop, container);
    }
  }

  return {
    renderTodo,
    showNewTodoCard,
    makeTextSeamlessEditable,
    openTodoContextMenu,
    closeTodoContextMenu,
    openTimePickerDrawer,
    closeTimePickerDrawer,
    bindContextHandlers,
    bindFooterFormatButtons,
    deleteTodoItem,
    setFooterFmtLive
  };
})();
