/* Zen Sticky — aggregated timeline view with bottom slide-up drawer for editing & creating */
window.Zen = window.Zen || {};

Zen.Timeline = (function () {
  let targetTimelineTask = null;
  let targetTimelineCat = null;
  let targetTimelineIso = '';
  let isNewTimelineMode = false;

  function renderTimelineNodeRow(task, activeCat, showCategoryBadge) {
    const row = document.createElement('div');
    row.className = `relative flex gap-2 group z-10 transition-all select-none cursor-pointer py-1.5 px-1 rounded hover:bg-black/[0.02] timeline-row-item ${task.completed ? 'opacity-50' : ''}`;
    row.setAttribute('title', '双击从底部滑出编辑 · 点击圆点标记完成');
    row.setAttribute('tabindex', '0');

    let imgHtml = '';
    if (task.image) {
      imgHtml = `<img src="${task.image}" class="max-h-20 rounded border border-black/10 mt-1 cursor-pointer" data-fullsrc="1"/>`;
    }

    const bucketInfo = task._bucketInfo;
    const isOverdue = bucketInfo.bucket === 'overdue';
    const isSomeday = bucketInfo.bucket === 'someday';

    // 精美空心圆环节点（实心底色遮罩下层中轴线，呈现纯净圆环）
    let dotHtml;
    if (task.completed) {
      dotHtml = `<div class="timeline-node-circle w-3.5 h-3.5 rounded-full !bg-blue-600 border-2 border-blue-600 text-white flex items-center justify-center text-[7.5px] font-bold flex-shrink-0 shadow-2xs">✓</div>`;
    } else if (isOverdue) {
      dotHtml = `<div class="timeline-node-circle w-3.5 h-3.5 rounded-full border-2 border-rose-400 group-hover:border-rose-600 group-hover:scale-115 transition-all flex-shrink-0 shadow-2xs"></div>`;
    } else if (isSomeday) {
      dotHtml = `<div class="timeline-node-circle w-3.5 h-3.5 rounded-full border-2 border-slate-300 group-hover:border-slate-500 group-hover:scale-115 transition-all flex-shrink-0 shadow-2xs"></div>`;
    } else {
      dotHtml = `<div class="timeline-node-circle w-3.5 h-3.5 rounded-full border-2 border-blue-400 group-hover:border-blue-600 group-hover:scale-115 transition-all flex-shrink-0 shadow-2xs"></div>`;
    }

    let categoryBadgeHtml = '';
    if (showCategoryBadge && task._catName) {
      categoryBadgeHtml = `<span class="text-[8px] font-medium px-1 py-0.2 rounded flex-shrink-0" style="background-color: ${task._catColor}20; color: ${task._catColor};">${Zen.escapeHtml(task._catName)}</span>`;
    }

    let subtaskBadgeHtml = '';
    const stList = (task._rawItem && task._rawItem.subtasks) || [];
    if (stList.length > 0) {
      const stDone = stList.filter((s) => s.completed).length;
      const stAll = stList.length;
      const allDone = stDone === stAll;
      subtaskBadgeHtml = `<span class="subtask-progress-badge ${allDone ? 'all-done' : ''} text-[7.5px] px-1 py-0" title="子任务: ${stDone}/${stAll}"><span>${allDone ? '✓' : '☷'}</span><span>${stDone}/${stAll}</span></span>`;
    }

    const displayTimeStr = isSomeday ? '⏳ 待定' : Zen.formatSmartDateTime(task.dueDatetime);

    row.innerHTML = `
      <!-- 节点列：固定16px宽，圆心精确对齐主轴 -->
      <div class="w-4 flex items-center justify-center flex-shrink-0 relative z-10 pt-0.5 btn-toggle-node" title="${task.completed ? '撤销完成' : '标记完成'}" role="checkbox" aria-checked="${!!task.completed}" tabindex="0">
        ${dotHtml}
      </div>
      <!-- 待办内容区 -->
      <div class="flex-1 timeline-content-wrap cursor-pointer overflow-hidden min-w-0 pb-0.5">
        <div class="flex items-center justify-between text-[9px] mb-0.5 gap-1">
          <div class="flex items-center gap-1 overflow-hidden min-w-0 flex-wrap">
            <span class="font-mono font-bold ${isOverdue ? 'text-rose-600' : 'text-slate-500'} time-display truncate whitespace-nowrap">
              ${isSomeday ? displayTimeStr : '📅 ' + displayTimeStr}
            </span>
            ${categoryBadgeHtml}
            ${subtaskBadgeHtml}
          </div>
          <button class="btn-del-item opacity-0 group-hover:opacity-100 text-slate-400 hover:text-rose-500 text-[10px] px-0.5 flex-shrink-0" title="删除" aria-label="删除">&times;</button>
        </div>
        <div class="text-[11.5px] text-slate-800 leading-snug text-display select-text todo-text-clamp break-words ${task.completed ? 'line-through text-slate-400 font-normal' : 'font-medium'}" title="${Zen.escapeHtml(task.text)}">
          ${Zen.formatTodoText(task.text)}
        </div>
        ${imgHtml}
      </div>`;

    const img = row.querySelector('img[data-fullsrc]');
    if (img) img.onclick = (e) => { e.stopPropagation(); Zen.openImageModal(task.image); };

    row.querySelector('.btn-toggle-node').onclick = (e) => {
      e.stopPropagation();
      task._rawItem.completed = !task._rawItem.completed;
      Zen.save();
      Zen.renderContent(activeCat, { scrollTop: Zen.getScrollPreserve() });
      Zen.showToast(task._rawItem.completed ? '已完成待办' : '已恢复至待办');
    };

    row.querySelector('.btn-del-item').onclick = (e) => {
      e.stopPropagation();
      Zen.Todo.deleteTodoItem(task._rawItem, task._sourceCategory);
      Zen.renderContent(activeCat, { scrollTop: Zen.getScrollPreserve() });
    };

    // 双击从底部滑出编辑抽屉，不拉长便签
    row.ondblclick = (e) => {
      if (e.target.closest('.btn-toggle-node') || e.target.closest('.btn-del-item') || e.target.tagName === 'IMG') return;
      e.stopPropagation();
      openTimelineDrawer(task, activeCat, false);
    };

    return row;
  }

  /* ============================================================
     Bottom Slide-Up Timeline Drawer (底部滑出编辑抽屉)
     ============================================================ */
  function openTimelineDrawer(task, activeCat, isNew = false) {
    bindTimelineDrawerControls();
    targetTimelineTask = task;
    targetTimelineCat = activeCat;
    isNewTimelineMode = isNew;

    const titleEl = document.getElementById('tl-drawer-title');
    const iconEl = document.getElementById('tl-drawer-icon');
    const textIn = document.getElementById('tl-drawer-text-in');
    const btnDel = document.getElementById('tl-drawer-btn-del');
    const catWrap = document.getElementById('tl-drawer-cat-wrap');
    const catSelect = document.getElementById('tl-drawer-cat-select');
    const dateChip = document.getElementById('tl-drawer-date-chip');
    const bucketWrap = document.getElementById('tl-drawer-bucket-chips');

    if (bucketWrap) {
      bucketWrap.innerHTML = Zen.renderTimeBucketChipsHtml();
      bucketWrap.querySelectorAll('.chip-bucket').forEach((btn) => {
        btn.onclick = (e) => {
          e.stopPropagation();
          targetTimelineIso = btn.dataset.iso;
          updateDateChip();
        };
      });
    }

    const updateDateChip = () => {
      if (dateChip) {
        dateChip.textContent = targetTimelineIso ? `📅 ${Zen.formatSmartDateTime(targetTimelineIso)}` : '⏳ 待定 (点击设置)';
      }
    };

    if (isNew) {
      if (titleEl) titleEl.textContent = '新建日程事项';
      if (iconEl) iconEl.textContent = '🕒';
      if (textIn) textIn.value = '';
      if (btnDel) btnDel.classList.add('hidden');
      if (catWrap) catWrap.classList.remove('hidden');

      let defaultIso = Zen.getIsoDatetime(0, 18, 0);
      if (activeCat.timelinePeriodScope === 'week') defaultIso = Zen.getIsoDatetime(2, 10, 0);
      else if (activeCat.timelinePeriodScope === 'month') defaultIso = Zen.getIsoDatetime(7, 18, 0);
      else if (activeCat.timelinePeriodScope === 'someday') defaultIso = '';
      targetTimelineIso = defaultIso;

      const todoCategories = Zen.state.categories.filter(
        (c) => c.type === 'todo' || (c.todoItems && c.todoItems.length > 0 && c.type !== 'timeline')
      );
      const availableCategories = todoCategories.length ? todoCategories : [activeCat];
      const defaultTargetId = activeCat.timelineCategoryScope !== 'all'
        ? activeCat.timelineCategoryScope
        : availableCategories[0].id;

      if (catSelect) {
        catSelect.innerHTML = availableCategories.map((c) =>
          `<option value="${c.id}" ${c.id === defaultTargetId ? 'selected' : ''}>${Zen.escapeHtml(c.name)}</option>`
        ).join('');
      }
    } else {
      if (titleEl) titleEl.textContent = '编辑日程事项';
      if (iconEl) iconEl.textContent = '✏️';
      if (textIn) textIn.value = (task && task.text) || '';
      if (btnDel) btnDel.classList.remove('hidden');
      if (catWrap) catWrap.classList.add('hidden');
      targetTimelineIso = (task && task.dueDatetime) || '';
    }

    updateDateChip();
    Zen.Shell.openDrawer('timeline-edit-drawer');
    setTimeout(() => {
      if (textIn) {
        textIn.focus();
        textIn.select();
      }
    }, 60);
  }

  function closeTimelineDrawer() {
    const el = document.getElementById('timeline-edit-drawer');
    if (el) el.classList.remove('drawer-open');
    targetTimelineTask = null;
    targetTimelineCat = null;
  }

  function bindTimelineDrawerControls() {
    if (Zen._timelineDrawerBound) return;
    Zen._timelineDrawerBound = true;

    const btnClose = document.getElementById('btn-close-timeline-drawer');
    const btnCancel = document.getElementById('tl-drawer-btn-cancel');
    const btnSave = document.getElementById('tl-drawer-btn-save');
    const btnDel = document.getElementById('tl-drawer-btn-del');
    const textIn = document.getElementById('tl-drawer-text-in');
    const dateChip = document.getElementById('tl-drawer-date-chip');
    const catSelect = document.getElementById('tl-drawer-cat-select');

    if (btnClose) btnClose.onclick = (e) => { e.stopPropagation(); closeTimelineDrawer(); };
    if (btnCancel) btnCancel.onclick = (e) => { e.stopPropagation(); closeTimelineDrawer(); };

    // Format buttons
    const btnBold = document.getElementById('tl-btn-bold');
    const btnItalic = document.getElementById('tl-btn-italic');
    const btnUnderline = document.getElementById('tl-btn-underline');
    const btnWavy = document.getElementById('tl-btn-wavy');

    if (btnBold) btnBold.onclick = (e) => { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '**'); };
    if (btnItalic) btnItalic.onclick = (e) => { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '*'); };
    if (btnUnderline) btnUnderline.onclick = (e) => { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '++'); };
    if (btnWavy) btnWavy.onclick = (e) => { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '~'); };

    if (dateChip) {
      dateChip.onclick = (e) => {
        e.stopPropagation();
        Zen.Todo.openTimePickerDrawer({ dueDatetime: targetTimelineIso, text: textIn ? textIn.value : '' }, null, (iso) => {
          targetTimelineIso = iso;
          dateChip.textContent = iso ? `📅 ${Zen.formatSmartDateTime(iso)}` : '⏳ 待定 (点击设置)';
        });
      };
    }

    if (btnDel) {
      btnDel.onclick = (e) => {
        e.stopPropagation();
        if (targetTimelineTask) {
          Zen.Todo.deleteTodoItem(targetTimelineTask._rawItem, targetTimelineTask._sourceCategory);
          if (targetTimelineCat) Zen.renderContent(targetTimelineCat);
        }
        closeTimelineDrawer();
      };
    }

    const handleSave = () => {
      const val = textIn ? textIn.value.trim() : '';
      if (!val) {
        closeTimelineDrawer();
        return;
      }
      if (isNewTimelineMode) {
        const targetId = catSelect ? catSelect.value : targetTimelineCat.id;
        const targetCat = Zen.state.categories.find((c) => c.id === targetId) || targetTimelineCat;
        if (!targetCat.todoItems) targetCat.todoItems = [];
        targetCat.todoItems.unshift({
          id: Zen.uid('td'),
          dueDatetime: targetTimelineIso,
          text: val,
          completed: false,
          sortOrder: 0
        });
        Zen.save();
        if (targetTimelineCat) Zen.renderContent(targetTimelineCat);
        Zen.showToast(`已添加至【${targetCat.name}】`);
        Zen.scheduleDueChecks();
      } else if (targetTimelineTask) {
        targetTimelineTask._rawItem.text = val;
        targetTimelineTask._rawItem.dueDatetime = targetTimelineIso;
        Zen.save();
        if (targetTimelineCat) Zen.renderContent(targetTimelineCat);
        Zen.showToast('日程事项已更新');
        Zen.scheduleDueChecks();
      }
      closeTimelineDrawer();
    };

    if (btnSave) btnSave.onclick = (e) => { e.stopPropagation(); handleSave(); };

    if (textIn) {
      textIn.onkeydown = (e) => {
        if (e.key === 'Enter') { e.preventDefault(); handleSave(); }
        if (e.key === 'Escape') { e.preventDefault(); closeTimelineDrawer(); }
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'b') { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '**'); }
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'i') { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '*'); }
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'u') { e.preventDefault(); Zen.wrapSelectionInInput(textIn, '++'); }
      };
    }
  }

  function renderTimeline(container, cat, opts = {}) {
    if (!cat.timelineCategoryScope) cat.timelineCategoryScope = 'all';
    if (!cat.timelinePeriodScope) cat.timelinePeriodScope = 'day';
    const targetScope = cat.timelineCategoryScope;
    const targetPeriod = cat.timelinePeriodScope;

    const todoCategories = Zen.state.categories.filter(
      (c) => c.type === 'todo' || (c.todoItems && c.todoItems.length > 0 && c.type !== 'timeline')
    );

    let collectedTasks = [];
    const pushFrom = (sourceCat) => {
      (sourceCat.todoItems || []).forEach((item) => {
        collectedTasks.push({
          ...item,
          _catId: sourceCat.id,
          _catName: sourceCat.name,
          _catColor: sourceCat.tabColor,
          _sourceCategory: sourceCat,
          _rawItem: item
        });
      });
    };

    if (targetScope === 'all') todoCategories.forEach(pushFrom);
    else {
      const sourceCat = Zen.state.categories.find((c) => c.id === targetScope) || cat;
      pushFrom(sourceCat);
    }

    collectedTasks.forEach((task) => {
      task._bucketInfo = Zen.classifyItemDateBucket(task.dueDatetime, task.completed);
    });

    const countOverdue = collectedTasks.filter((t) => t._bucketInfo.bucket === 'overdue').length;
    const countDay = collectedTasks.filter((t) => ['overdue', 'today', 'tomorrow', 'day_after'].includes(t._bucketInfo.bucket)).length;
    const countWeek = collectedTasks.filter((t) => ['overdue', 'today', 'tomorrow', 'day_after', 'this_week'].includes(t._bucketInfo.bucket)).length;
    const countMonth = collectedTasks.filter((t) => ['overdue', 'today', 'tomorrow', 'day_after', 'this_week', 'this_month'].includes(t._bucketInfo.bucket)).length;
    const countSomeday = collectedTasks.filter((t) => t._bucketInfo.bucket === 'someday').length;
    const countAll = collectedTasks.length;

    let displayTasks = collectedTasks.filter((task) => {
      const b = task._bucketInfo.bucket;
      if (targetPeriod === 'day') return ['overdue', 'today', 'tomorrow', 'day_after'].includes(b);
      if (targetPeriod === 'week') return ['overdue', 'today', 'tomorrow', 'day_after', 'this_week'].includes(b);
      if (targetPeriod === 'month') return ['overdue', 'today', 'tomorrow', 'day_after', 'this_week', 'this_month'].includes(b);
      if (targetPeriod === 'someday') return b === 'someday';
      return true;
    });

    displayTasks.sort((a, b) => {
      if (a._bucketInfo.order !== b._bucketInfo.order) return a._bucketInfo.order - b._bucketInfo.order;
      if (a.dueDatetime && b.dueDatetime) return new Date(a.dueDatetime) - new Date(b.dueDatetime);
      return 0;
    });

    const completedCount = displayTasks.filter((t) => t.completed).length;
    const periodNames = { day: '近几日', week: '按周', month: '按月', someday: '待定', all: '全部' };
    const scopeName = targetScope === 'all' ? '全部便签' : (Zen.state.categories.find((c) => c.id === targetScope)?.name || '当前');
    Zen.Shell.setFooterStats(`🕒 ${scopeName} · ${periodNames[targetPeriod] || targetPeriod} (${completedCount}/${displayTasks.length}) · 逾期${countOverdue}`);

    const wrap = document.createElement('div');
    wrap.className = 'flex-1 flex flex-col overflow-hidden relative cursor-default select-none';

    const scopeBar = document.createElement('div');
    scopeBar.className = 'px-2 pt-1 pb-0.5 flex items-center justify-between gap-1.5 text-[9.5px] border-b border-black/[0.04] bg-white/70 backdrop-blur-xs flex-shrink-0 z-20 zen-toolbar';
    let optionsHtml = `<option value="all" ${targetScope === 'all' ? 'selected' : ''}>🌐 全部待办便签 (${collectedTasks.length})</option>`;
    todoCategories.forEach((tc) => {
      optionsHtml += `<option value="${tc.id}" ${targetScope === tc.id ? 'selected' : ''}>📌 ${Zen.escapeHtml(tc.name)} (${(tc.todoItems || []).length})</option>`;
    });
    scopeBar.innerHTML = `
      <div class="flex items-center gap-1 text-slate-500 font-semibold flex-shrink-0"><span>📁</span><span>范围:</span></div>
      <select id="timeline-scope-select" class="flex-1 text-[10px] font-medium bg-slate-50 hover:bg-white border border-slate-200 rounded px-1.5 py-0.5 text-slate-800 focus:outline-none focus:border-blue-500 cursor-pointer truncate" aria-label="时间轴范围">
        ${optionsHtml}
      </select>`;
    scopeBar.querySelector('#timeline-scope-select').onchange = (e) => {
      cat.timelineCategoryScope = e.target.value;
      Zen.save();
      Zen.renderContent(cat);
    };
    wrap.appendChild(scopeBar);

    const filterBar = document.createElement('div');
    filterBar.className = 'px-2 py-1 flex items-center justify-between border-b border-black/[0.04] bg-white/50 backdrop-blur-xs flex-shrink-0 z-20 zen-toolbar';
    const periodChips = [
      { id: 'day', label: '近几日', badge: countDay },
      { id: 'week', label: '按周', badge: countWeek },
      { id: 'month', label: '按月', badge: countMonth },
      { id: 'someday', label: '待定', badge: countSomeday },
      { id: 'all', label: '全部', badge: countAll }
    ];
    const chipsWrap = document.createElement('div');
    chipsWrap.className = 'flex items-center gap-1 overflow-x-auto zen-no-scroll flex-1 py-0.5';
    chipsWrap.setAttribute('role', 'tablist');
    periodChips.forEach((p) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.setAttribute('role', 'tab');
      btn.setAttribute('aria-selected', targetPeriod === p.id ? 'true' : 'false');
      const isActive = targetPeriod === p.id;
      btn.className = `px-2 py-0.5 rounded-full text-[9px] font-semibold whitespace-nowrap transition-all flex items-center gap-1 ${
        isActive ? 'bg-blue-600 text-white shadow-xs' : 'text-slate-600 hover:bg-black/5 hover:text-slate-900 bg-slate-100/70'
      }`;
      btn.innerHTML = `<span>${p.label}</span><span class="text-[8px] px-1 py-0.2 rounded-full font-bold leading-none ${
        isActive ? 'bg-white text-blue-700' : 'bg-black/5 text-slate-500'
      }">${p.badge}</span>`;
      btn.onclick = (e) => {
        e.stopPropagation();
        cat.timelinePeriodScope = p.id;
        Zen.save();
        Zen.renderContent(cat);
      };
      chipsWrap.appendChild(btn);
    });
    filterBar.appendChild(chipsWrap);
    wrap.appendChild(filterBar);

    const listScroll = document.createElement('div');
    listScroll.className = 'flex-1 overflow-y-auto zen-scroll relative px-2 py-1.5 flex flex-col min-h-full';
    listScroll.setAttribute('role', 'list');

    if (displayTasks.length === 0) {
      const emptyBox = document.createElement('div');
      emptyBox.className = 'py-12 text-center text-slate-400 text-[11px] cursor-pointer flex flex-col items-center justify-center gap-1 hover:text-slate-600';
      emptyBox.innerHTML = `
        <span class="text-lg">🕒</span>
        <span class="font-medium">该范围内暂无待办</span>
        <span class="text-[9px] text-blue-600 bg-blue-50 px-1.5 py-0.5 rounded font-semibold">双击空白添加日程</span>`;
      emptyBox.onclick = (e) => { e.stopPropagation(); openTimelineDrawer(null, cat, true); };
      listScroll.appendChild(emptyBox);
    } else {
      // 连续贯穿整条时间轴的中轴线（位于圆环下方，被圆环实心遮罩）
      const trackLine = document.createElement('div');
      trackLine.className = 'timeline-track-line';
      listScroll.appendChild(trackLine);

      let lastBucketLabel = null;
      displayTasks.forEach((task) => {
        const bucketInfo = task._bucketInfo;
        if (bucketInfo.label !== lastBucketLabel) {
          lastBucketLabel = bucketInfo.label;
          const isOverdueGroup = bucketInfo.bucket === 'overdue';
          const groupHeader = document.createElement('div');
          groupHeader.className = `timeline-sticky-header flex items-center gap-2 pt-2 pb-1 text-[9.5px] font-bold select-none ${isOverdueGroup ? 'text-rose-600' : 'text-slate-700'}`;
          groupHeader.innerHTML = `
            <div class="w-4 flex items-center justify-center flex-shrink-0">
              <div class="w-1.5 h-1.5 rounded-full ${isOverdueGroup ? 'bg-rose-400' : 'bg-blue-400'} ring-2 ring-white z-10"></div>
            </div>
            <span class="px-1.5 py-0.2 rounded text-[9px] font-semibold ${isOverdueGroup ? 'bg-rose-50 text-rose-700' : 'bg-blue-50 text-blue-700'}">${bucketInfo.label}</span>
            <div class="flex-1 h-[1px] ${isOverdueGroup ? 'bg-rose-100' : 'bg-blue-100'}"></div>`;
          listScroll.appendChild(groupHeader);
        }
        listScroll.appendChild(renderTimelineNodeRow(task, cat, targetScope === 'all'));
      });

      const bottomBlankHint = document.createElement('div');
      bottomBlankHint.className = 'py-3 text-center text-[9.5px] text-slate-400 hover:text-blue-600 transition-colors cursor-pointer select-none mt-auto';
      bottomBlankHint.innerHTML = '+ 双击空白添加待办日程';
      bottomBlankHint.onclick = (e) => { e.stopPropagation(); openTimelineDrawer(null, cat, true); };
      listScroll.appendChild(bottomBlankHint);
    }

    listScroll.ondblclick = (e) => {
      if (e.target.closest('.timeline-row-item') || e.target.closest('input')) return;
      openTimelineDrawer(null, cat, true);
    };
    wrap.ondblclick = (e) => {
      if (e.target.closest('.zen-scroll') || e.target.closest('input')) return;
      openTimelineDrawer(null, cat, true);
    };

    wrap.appendChild(listScroll);
    container.appendChild(wrap);

    if (typeof opts.scrollTop === 'number') {
      Zen.restoreScroll(opts.scrollTop, container);
    }
  }

  return {
    renderTimeline,
    openTimelineDrawer,
    closeTimelineDrawer
  };
})();
