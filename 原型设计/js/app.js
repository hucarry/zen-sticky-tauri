/* Zen Sticky — application bootstrap & tab lifecycle */
window.Zen = window.Zen || {};

Zen.state = {
  categories: [],
  activeCatId: null,
  unlockedSecretCatIds: new Set(),
  selectedNewTabColor: null,
  selectedNewTabTheme: null,
  contextTargetCatId: null,
  pendingDeleteCatId: null,
  notifiedDueIds: new Set()
};

Zen.save = function save() {
  Zen.Storage.saveCategories(Zen.state.categories);
};

Zen.renderContent = function renderContent(cat, opts = {}) {
  const container = document.getElementById('zen-content-area');
  if (!container || !cat) return;
  container.innerHTML = '';
  container.className = 'flex-1 flex flex-col min-h-0 relative overflow-hidden zen-fade';
  container.setAttribute('aria-live', 'polite');

  if (cat.type === 'timeline') Zen.Timeline.renderTimeline(container, cat, opts);
  else if (cat.type === 'todo') Zen.Todo.renderTodo(container, cat, opts);
  else if (cat.type === 'normal') Zen.Editor.mountMemo(container, cat);
  else if (cat.type === 'secret') Zen.renderSecret(container, cat);
};

Zen.renderSecret = function renderSecret(container, cat) {
  if (!cat.password) cat.password = '1234';
  if (!Zen.state.unlockedSecretCatIds.has(cat.id)) {
    Zen.renderSecretLockScreen(container, cat);
  } else {
    Zen.Editor.mountMemo(container, cat);
  }
};

Zen.renderSecretLockScreen = function renderSecretLockScreen(container, cat) {
  Zen.Shell.setFooterStats('🔒 私密便签已锁定');

  const blurredContent = document.createElement('div');
  blurredContent.className = 'flex-1 flex flex-col px-2.5 py-1.5 overflow-hidden relative select-none pointer-events-none filter blur-[7px] opacity-25';
  blurredContent.innerHTML = cat.memoHtml || '<div></div>';
  container.appendChild(blurredContent);

  const overlay = document.createElement('div');
  overlay.className = 'absolute inset-0 flex items-center justify-center bg-white/45 backdrop-blur-md z-20 select-none p-3 zen-fade';
  overlay.innerHTML = `
    <div class="bg-white/95 backdrop-blur-md rounded-2xl shadow-2xl border border-slate-200/90 p-4 flex flex-col items-center gap-2.5 w-44 text-center select-none zen-fade" role="dialog" aria-label="私密密码">
      <div class="flex items-center gap-1.5 text-[11px] font-bold text-slate-800">
        <span>🔒</span><span>输入 4 位私密密码</span>
      </div>
      <div class="w-full">
        <input type="password" id="secret-pin-input" maxlength="4" placeholder="••••" inputmode="numeric" autocomplete="off" class="w-full text-center text-sm font-mono font-bold tracking-[0.35em] border border-slate-300 rounded-xl px-2 py-1.5 focus:border-rose-500 focus:ring-2 focus:ring-rose-200 focus:outline-none bg-white text-slate-800" aria-label="四位密码"/>
      </div>
      <div class="text-[8.5px] text-slate-400 flex items-center gap-1 cursor-pointer hover:text-slate-600" id="quick-fill-pwd" title="演示：填入默认密码">
        <span>默认:</span>
        <span class="font-mono font-bold text-rose-500 bg-rose-50 px-1 py-0.2 rounded border border-rose-100">1234</span>
      </div>
    </div>`;
  container.appendChild(overlay);

  const pinInput = overlay.querySelector('#secret-pin-input');
  const checkUnlock = () => {
    const val = pinInput.value.trim();
    const targetPwd = cat.password || '1234';
    if (val.length >= targetPwd.length) {
      if (val === targetPwd) {
        Zen.state.unlockedSecretCatIds.add(cat.id);
        Zen.renderContent(cat);
        Zen.showToast('🔓 已解锁私密便签');
      } else {
        pinInput.classList.add('border-rose-500', 'bg-rose-50');
        pinInput.value = '';
        pinInput.placeholder = '错误';
        setTimeout(() => {
          pinInput.classList.remove('border-rose-500', 'bg-rose-50');
          pinInput.placeholder = '••••';
          pinInput.focus();
        }, 800);
        Zen.showToast('❌ 密码错误');
      }
    }
  };
  pinInput.oninput = checkUnlock;
  pinInput.onkeydown = (e) => { if (e.key === 'Enter') checkUnlock(); };
  const quickFill = overlay.querySelector('#quick-fill-pwd');
  if (quickFill) {
    quickFill.onclick = () => {
      pinInput.value = cat.password || '1234';
      checkUnlock();
    };
  }
  setTimeout(() => pinInput.focus(), 60);
};

Zen.updateHeaderButtons = function updateHeaderButtons(cat) {
  const mdBtn = document.getElementById('btn-md-help');
  const mdPopover = document.getElementById('md-help-popover');
  const lockBtn = document.getElementById('btn-lock-secret');
  if (!mdBtn) return;

  const isMemoType = cat && (cat.type === 'normal' || cat.type === 'secret');
  const secretUnlocked = cat && cat.type === 'secret' && Zen.state.unlockedSecretCatIds.has(cat.id);

  if (isMemoType && (cat.type === 'normal' || secretUnlocked)) {
    mdBtn.disabled = false;
    mdBtn.classList.remove('opacity-25', 'cursor-not-allowed', 'pointer-events-none');
    mdBtn.classList.add('hover:bg-slate-100', 'hover:text-slate-800', 'cursor-pointer');
    mdBtn.setAttribute('title', 'Markdown 语法 (M↓)');
    mdBtn.setAttribute('aria-disabled', 'false');
  } else {
    mdBtn.disabled = true;
    mdBtn.classList.add('opacity-25', 'cursor-not-allowed', 'pointer-events-none');
    mdBtn.classList.remove('hover:bg-slate-100', 'hover:text-slate-800', 'cursor-pointer');
    mdBtn.setAttribute('title', cat && cat.type === 'secret' ? '解锁后可用 Markdown 帮助' : 'Markdown 语法 (仅记事模式)');
    mdBtn.setAttribute('aria-disabled', 'true');
    if (mdPopover) mdPopover.classList.add('hidden');
  }

  if (lockBtn) {
    if (secretUnlocked) {
      lockBtn.classList.remove('hidden');
      lockBtn.onclick = (e) => {
        e.stopPropagation();
        Zen.state.unlockedSecretCatIds.delete(cat.id);
        Zen.renderContent(cat);
        Zen.updateHeaderButtons(cat);
        Zen.showToast('🔒 已重新锁定');
      };
    } else {
      lockBtn.classList.add('hidden');
      lockBtn.onclick = null;
    }
  }
};

Zen.renderTabs = function renderTabs() {
  const scrollArea = document.getElementById('sidebar-tabs-scroll');
  if (!scrollArea) return;
  scrollArea.innerHTML = '';
  scrollArea.setAttribute('role', 'tablist');
  scrollArea.setAttribute('aria-label', '便签标签');
  scrollArea.setAttribute('aria-orientation', 'vertical');

  Zen.state.categories.forEach((cat) => {
    const isActive = cat.id === Zen.state.activeCatId;
    const tab = document.createElement('div');
    tab.className = `zen-tab ${isActive ? 'zen-tab-active' : ''}`;
    tab.style.backgroundColor = cat.tabColor;
    tab.dataset.catId = cat.id;
    tab.setAttribute('role', 'tab');
    tab.setAttribute('tabindex', isActive ? '0' : '-1');
    tab.setAttribute('aria-selected', isActive ? 'true' : 'false');
    tab.setAttribute('aria-label', `${cat.name} (${(Zen.TYPE_META[cat.type] || {}).label || cat.type})`);

    const typeLabel = (Zen.TYPE_META[cat.type] || {}).label || '便签';
    tab.title = `${cat.name} (${typeLabel}) · 右键管理 · ←→ 切换`;
    tab.innerHTML = `
      <span class="zen-tab-icon">${Zen.Shell.getTabTypeIcon(cat.type)}</span>
      <span class="zen-tab-text">${Zen.Shell.getTabShortName(cat.name)}</span>`;

    tab.onclick = (e) => {
      e.stopPropagation();
      Zen.switchTab(cat.id);
      Zen.Shell.centerTabInWatchDial(tab);
    };
    tab.oncontextmenu = (e) => {
      e.preventDefault();
      e.stopPropagation();
      Zen.openTabContextMenu(cat.id);
    };
    tab.onkeydown = (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        Zen.switchTab(cat.id);
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowRight') {
        e.preventDefault();
        Zen.Shell.focusTabByOffset(1);
        const next = scrollArea.querySelector('.zen-tab-active');
        if (next) next.focus();
      }
      if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') {
        e.preventDefault();
        Zen.Shell.focusTabByOffset(-1);
        const next = scrollArea.querySelector('.zen-tab-active');
        if (next) next.focus();
      }
      if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) {
        e.preventDefault();
        Zen.openTabContextMenu(cat.id);
      }
    };
    scrollArea.appendChild(tab);
  });

  const inlineAddTab = document.createElement('div');
  inlineAddTab.className = 'zen-tab zen-tab-add';
  inlineAddTab.title = '新建便签标签';
  inlineAddTab.setAttribute('role', 'button');
  inlineAddTab.setAttribute('tabindex', '0');
  inlineAddTab.setAttribute('aria-label', '新建便签标签');
  inlineAddTab.innerHTML = `<svg style="width: 11px; height: 11px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>`;
  const openAdd = (e) => { e.stopPropagation(); Zen.openNewTabPopover(); };
  inlineAddTab.onclick = openAdd;
  inlineAddTab.onkeydown = (e) => {
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openAdd(e); }
  };
  scrollArea.appendChild(inlineAddTab);
  requestAnimationFrame(() => Zen.Shell.updateWatchCrownPhysics());
};

Zen.switchTab = function switchTab(id) {
  // Auto-lock all secrets when leaving
  Zen.state.unlockedSecretCatIds.clear();
  if (Zen.Todo && typeof Zen.Todo.setFooterFmtLive === 'function') {
    Zen.Todo.setFooterFmtLive(null);
  }

  const cat = Zen.state.categories.find((c) => c.id === id) || Zen.state.categories[0];
  if (!cat) return;
  Zen.state.activeCatId = cat.id;
  Zen.Storage.setActiveCatId(cat.id);
  Zen.renderTabs();
  Zen.Shell.applyTheme(cat.theme || Zen.PALETTES[0], cat);
  Zen.updateHeaderButtons(cat);
  Zen.renderContent(cat);
};

/* ---------- New tab ---------- */
Zen.renderNewTabColorDots = function renderNewTabColorDots() {
  const dotsWrap = document.getElementById('new-tab-color-dots');
  if (!dotsWrap) return;
  dotsWrap.innerHTML = '';
  Zen.PALETTES.forEach((p) => {
    const dot = document.createElement('button');
    const isSelected = p.tabColor === Zen.state.selectedNewTabColor;
    dot.type = 'button';
    dot.title = p.name;
    dot.setAttribute('aria-label', p.name);
    dot.className = `w-4 h-4 rounded-full border flex items-center justify-center transition-all ${
      isSelected ? 'ring-2 ring-purple-600 scale-110 border-white' : 'border-black/15 hover:scale-105'
    }`;
    dot.style.backgroundColor = p.tabColor;
    dot.onclick = (e) => {
      e.stopPropagation();
      Zen.state.selectedNewTabColor = p.tabColor;
      Zen.state.selectedNewTabTheme = p;
      Zen.renderNewTabColorDots();
    };
    dotsWrap.appendChild(dot);
  });
};

Zen.openNewTabPopover = function openNewTabPopover() {
  const nameIn = document.getElementById('new-tab-name-in');
  if (nameIn) nameIn.value = '';
  if (!Zen.state.selectedNewTabColor) {
    Zen.state.selectedNewTabColor = Zen.PALETTES[4].tabColor;
    Zen.state.selectedNewTabTheme = Zen.PALETTES[4];
  }
  Zen.renderNewTabColorDots();
  Zen.Shell.openDrawer('new-tab-popover', 'popover-open');
  setTimeout(() => { if (nameIn) nameIn.focus(); }, 60);
};

Zen.closeNewTabPopover = function closeNewTabPopover() {
  const el = document.getElementById('new-tab-popover');
  if (el) el.classList.remove('popover-open');
};

Zen.createCategory = function createCategory(type, name) {
  if (Zen.UNIQUE_TYPES.includes(type)) {
    const exists = Zen.state.categories.some((c) => c.type === type);
    if (exists) {
      Zen.showToast(`⚠️ 「${(Zen.TYPE_META[type] || {}).label || type}」全局唯一，已存在`);
      return null;
    }
  }
  if (!Zen.CREATABLE_TYPES.includes(type) && !Zen.UNIQUE_TYPES.includes(type)) {
    Zen.showToast('不支持的类型');
    return null;
  }

  const newCat = {
    id: Zen.uid('zen'),
    type,
    name: name || (type === 'todo' ? '待办清单' : '工作笔记'),
    tabColor: Zen.state.selectedNewTabColor || Zen.PALETTES[4].tabColor,
    theme: Zen.state.selectedNewTabTheme || Zen.PALETTES[4],
    isCompletedCollapsed: false
  };
  if (type === 'todo' || type === 'timeline') newCat.todoItems = [];
  else newCat.memoHtml = '<div></div>';
  if (type === 'secret') newCat.password = '1234';

  Zen.state.categories.push(newCat);
  Zen.save();
  return newCat;
};

/* ---------- Delete tab ---------- */
Zen.openDeleteTabDrawer = function openDeleteTabDrawer(catId) {
  if (Zen.state.categories.length <= 1) {
    Zen.showToast('⚠️ 至少保留一个便签标签');
    return;
  }
  const cat = Zen.state.categories.find((c) => c.id === catId);
  if (!cat) return;

  // Protect unique system tabs? Allow delete but migrate will re-seed on next load if missing — warn instead
  Zen.state.pendingDeleteCatId = catId;
  const title = document.getElementById('delete-tab-title-display');
  const hint = document.getElementById('delete-tab-hint-display');
  if (title) title.innerText = `确认删除便签【${cat.name}】？`;
  let detailHint = '删除后可在 Toast 中撤销';
  if ((cat.type === 'todo' || cat.type === 'timeline') && cat.todoItems) {
    detailHint = `包含 ${cat.todoItems.length} 项，删除后可撤销`;
  } else if (cat.type === 'normal' || cat.type === 'secret') {
    detailHint = '包含记事内容，删除后可撤销';
  }
  if (cat.type === 'timeline' || cat.type === 'secret') {
    detailHint += `（${Zen.TYPE_META[cat.type].label}为全局唯一类型）`;
  }
  if (hint) hint.innerText = detailHint;
  Zen.Shell.openDrawer('delete-tab-drawer');
};

Zen.closeDeleteTabDrawer = function closeDeleteTabDrawer() {
  const el = document.getElementById('delete-tab-drawer');
  if (el) el.classList.remove('drawer-open');
  Zen.state.pendingDeleteCatId = null;
};

Zen.confirmDeleteTab = function confirmDeleteTab() {
  const id = Zen.state.pendingDeleteCatId;
  if (!id) return;
  const idx = Zen.state.categories.findIndex((c) => c.id === id);
  if (idx < 0) return;
  const removed = Zen.state.categories[idx];
  const snap = JSON.parse(JSON.stringify(removed));
  const snapIdx = idx;
  Zen.state.categories.splice(idx, 1);
  if (Zen.state.activeCatId === id) {
    Zen.state.activeCatId = Zen.state.categories[Math.max(0, idx - 1)].id;
  }
  Zen.save();
  Zen.closeDeleteTabDrawer();
  Zen.switchTab(Zen.state.activeCatId);
  Zen.pushUndo({
    message: `已恢复便签【${snap.name}】`,
    restore: () => {
      Zen.state.categories.splice(snapIdx, 0, snap);
      Zen.save();
      Zen.switchTab(snap.id);
    }
  });
  Zen.showToast(`已删除【${removed.name}】`, {
    actionLabel: '撤销',
    onAction: () => Zen.runUndo(),
    duration: 4500
  });
};

/* ---------- Tab context: rename / recolor drawers ---------- */
Zen.openTabContextMenu = function openTabContextMenu(catId) {
  Zen.state.contextTargetCatId = catId;
  const cat = Zen.state.categories.find((c) => c.id === catId);
  if (cat) {
    const nameDisp = document.getElementById('ctx-tab-name-display');
    const iconDisp = document.getElementById('ctx-tab-icon-display');
    if (nameDisp) nameDisp.innerText = `便签【${cat.name}】`;
    if (iconDisp) iconDisp.innerText = (Zen.TYPE_META[cat.type] || {}).icon || '🏷️';
  }
  Zen.Shell.openDrawer('tab-context-menu');
};

Zen.closeTabContextMenu = function closeTabContextMenu() {
  const el = document.getElementById('tab-context-menu');
  if (el) el.classList.remove('drawer-open');
};

Zen.openRenameDrawer = function openRenameDrawer(catId) {
  const cat = Zen.state.categories.find((c) => c.id === (catId || Zen.state.contextTargetCatId));
  if (!cat) return;
  Zen.state.contextTargetCatId = cat.id;
  const input = document.getElementById('rename-tab-input');
  if (input) input.value = cat.name;
  Zen.Shell.openDrawer('rename-tab-drawer');
  setTimeout(() => { if (input) { input.focus(); input.select(); } }, 60);
};

Zen.confirmRename = function confirmRename() {
  const cat = Zen.state.categories.find((c) => c.id === Zen.state.contextTargetCatId);
  const input = document.getElementById('rename-tab-input');
  if (!cat || !input) return;
  const name = input.value.trim();
  if (!name) {
    Zen.showToast('名称不能为空');
    return;
  }
  cat.name = name;
  Zen.save();
  Zen.Shell.closeAllDrawers();
  Zen.renderTabs();
  if (cat.id === Zen.state.activeCatId) {
    const t = document.getElementById('note-title');
    if (t) t.innerText = cat.name;
  }
  Zen.showToast('标签已重命名');
};

Zen.openRecolorDrawer = function openRecolorDrawer(catId) {
  const cat = Zen.state.categories.find((c) => c.id === (catId || Zen.state.contextTargetCatId));
  if (!cat) return;
  Zen.state.contextTargetCatId = cat.id;
  const grid = document.getElementById('recolor-palette-grid');
  if (grid) {
    grid.innerHTML = '';
    Zen.PALETTES.forEach((p) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      const selected = cat.tabColor === p.tabColor;
      btn.className = `flex flex-col items-center gap-1 p-1.5 rounded-lg border transition-all ${
        selected ? 'border-purple-500 ring-2 ring-purple-300 bg-purple-50/50' : 'border-slate-200 hover:border-slate-400 bg-white'
      }`;
      btn.innerHTML = `
        <span class="w-6 h-6 rounded-full border border-black/10 shadow-sm" style="background:${p.tabColor}"></span>
        <span class="text-[8.5px] font-medium text-slate-600">${p.name}</span>`;
      btn.onclick = (e) => {
        e.stopPropagation();
        cat.tabColor = p.tabColor;
        cat.theme = p;
        Zen.save();
        Zen.Shell.closeAllDrawers();
        Zen.renderTabs();
        if (cat.id === Zen.state.activeCatId) Zen.Shell.applyTheme(p, cat);
        Zen.showToast(`已更换底色：${p.name}`);
      };
      grid.appendChild(btn);
    });
  }
  Zen.Shell.openDrawer('recolor-tab-drawer');
};

/* ---------- Export / Import ---------- */
Zen.exportBackup = function exportBackup() {
  const dataStr = JSON.stringify({
    version: Zen.BACKUP_VERSION,
    exportTime: new Date().toISOString(),
    categories: Zen.state.categories
  }, null, 2);
  const blob = new Blob([dataStr], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  const d = new Date();
  const dateStr = `${d.getFullYear()}${String(d.getMonth() + 1).padStart(2, '0')}${String(d.getDate()).padStart(2, '0')}_${String(d.getHours()).padStart(2, '0')}${String(d.getMinutes()).padStart(2, '0')}`;
  a.href = url;
  a.download = `便签数据备份_${dateStr}.json`;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
  Zen.showToast('已导出全部便签备份 💾');
};

Zen.importBackupFile = function importBackupFile(file) {
  if (!file) return;
  const reader = new FileReader();
  reader.onload = (event) => {
    try {
      const parsed = JSON.parse(event.target.result);
      const importedCats = parsed.categories || (Array.isArray(parsed) ? parsed : null);
      if (Array.isArray(importedCats) && importedCats.length > 0) {
        const prev = JSON.parse(JSON.stringify(Zen.state.categories));
        Zen.state.categories = Zen.Storage.migrateCategories(importedCats);
        Zen.save();
        Zen.pushUndo({
          message: '已恢复导入前数据',
          restore: () => {
            Zen.state.categories = prev;
            Zen.save();
            Zen.switchTab(Zen.state.categories[0].id);
          }
        });
        Zen.switchTab(Zen.state.categories[0].id);
        Zen.showToast('🎉 数据已恢复', {
          actionLabel: '撤销导入',
          onAction: () => Zen.runUndo(),
          duration: 5000
        });
      } else {
        Zen.showToast('⚠️ 备份文件格式不正确');
      }
    } catch (err) {
      Zen.showToast('⚠️ 导入失败，请检查文件');
    }
  };
  reader.readAsText(file);
};

/* ---------- Due notifications ---------- */
Zen.scheduleDueChecks = function scheduleDueChecks() {
  const check = () => {
    const now = Date.now();
    const soon = now + 15 * 60 * 1000;
    Zen.state.categories.forEach((cat) => {
      if (cat.type !== 'todo') return;
      (cat.todoItems || []).forEach((item) => {
        if (item.completed || !item.dueDatetime) return;
        const t = new Date(item.dueDatetime).getTime();
        if (isNaN(t)) return;
        const key = item.id + '@' + item.dueDatetime;
        if (Zen.state.notifiedDueIds.has(key)) return;
        if (t <= soon && t >= now - 60 * 1000) {
          Zen.state.notifiedDueIds.add(key);
          const title = t <= now ? '待办已到期' : '待办即将到期';
          Zen.notify(title, `${cat.name}: ${String(item.text).replace(/\*\*|\*|~/g, '').slice(0, 80)}`);
          if (t <= now) {
            Zen.showToast(`⏰ ${cat.name}: 有事项已到期`);
          }
        }
      });
    });
  };
  check();
  clearInterval(Zen._dueTimer);
  Zen._dueTimer = setInterval(check, 60 * 1000);
};

/* ---------- Bind UI ---------- */
Zen.bindUI = function bindUI() {
  Zen.Shell.bindChrome();
  Zen.Editor.setupBubbleBar();
  Zen.Editor.setupImageModal();
  Zen.Todo.bindContextHandlers();

  const btnCloseNew = document.getElementById('btn-close-new-tab-popover');
  if (btnCloseNew) btnCloseNew.onclick = (e) => { e.stopPropagation(); Zen.closeNewTabPopover(); };

  document.querySelectorAll('.type-choice-card').forEach((card) => {
    card.onclick = (e) => {
      e.stopPropagation();
      const type = card.dataset.type;
      const defaultName = card.dataset.defaultName;
      const entered = (document.getElementById('new-tab-name-in') || {}).value;
      const finalName = (entered && entered.trim()) || defaultName;
      const newCat = Zen.createCategory(type, finalName);
      if (!newCat) return;
      Zen.closeNewTabPopover();
      Zen.switchTab(newCat.id);
      setTimeout(() => {
        const newEl = document.querySelector(`[data-cat-id="${newCat.id}"]`);
        if (newEl) Zen.Shell.centerTabInWatchDial(newEl);
      }, 50);
      Zen.showToast(`已新建【${(Zen.TYPE_META[type] || {}).label || type}】`);
    };
  });

  const btnDelCurrent = document.getElementById('btn-delete-current-tab');
  if (btnDelCurrent) btnDelCurrent.onclick = () => Zen.openDeleteTabDrawer(Zen.state.activeCatId);

  const btnCloseDel = document.getElementById('btn-close-del-drawer');
  const btnCancelDel = document.getElementById('btn-cancel-del-tab');
  const btnConfirmDel = document.getElementById('btn-confirm-del-tab');
  if (btnCloseDel) btnCloseDel.onclick = (e) => { e.stopPropagation(); Zen.closeDeleteTabDrawer(); };
  if (btnCancelDel) btnCancelDel.onclick = (e) => { e.stopPropagation(); Zen.closeDeleteTabDrawer(); };
  if (btnConfirmDel) btnConfirmDel.onclick = (e) => { e.stopPropagation(); Zen.confirmDeleteTab(); };

  const btnCloseTabCtx = document.getElementById('btn-close-tab-ctx-drawer');
  if (btnCloseTabCtx) btnCloseTabCtx.onclick = (e) => { e.stopPropagation(); Zen.closeTabContextMenu(); };

  const btnCtxRename = document.getElementById('ctx-rename-tab');
  if (btnCtxRename) btnCtxRename.onclick = () => Zen.openRenameDrawer();

  const btnCtxColor = document.getElementById('ctx-change-color');
  if (btnCtxColor) btnCtxColor.onclick = () => Zen.openRecolorDrawer();

  const btnCtxExport = document.getElementById('ctx-export-json');
  if (btnCtxExport) btnCtxExport.onclick = () => { Zen.closeTabContextMenu(); Zen.exportBackup(); };

  const btnCtxImport = document.getElementById('ctx-import-json');
  const jsonInput = document.getElementById('json-backup-input');
  if (btnCtxImport && jsonInput) {
    btnCtxImport.onclick = () => { Zen.closeTabContextMenu(); jsonInput.click(); };
    jsonInput.onchange = (e) => {
      Zen.importBackupFile(e.target.files[0]);
      jsonInput.value = '';
    };
  }

  const btnCtxDelete = document.getElementById('ctx-delete-tab');
  if (btnCtxDelete) {
    btnCtxDelete.onclick = () => {
      const id = Zen.state.contextTargetCatId;
      Zen.closeTabContextMenu();
      if (id) Zen.openDeleteTabDrawer(id);
    };
  }

  // Rename drawer
  const btnRenameCancel = document.getElementById('btn-rename-cancel');
  const btnRenameOk = document.getElementById('btn-rename-confirm');
  const renameInput = document.getElementById('rename-tab-input');
  if (btnRenameCancel) btnRenameCancel.onclick = (e) => { e.stopPropagation(); Zen.Shell.closeAllDrawers(); };
  if (btnRenameOk) btnRenameOk.onclick = (e) => { e.stopPropagation(); Zen.confirmRename(); };
  if (renameInput) {
    renameInput.onkeydown = (e) => {
      if (e.key === 'Enter') { e.preventDefault(); Zen.confirmRename(); }
      if (e.key === 'Escape') Zen.Shell.closeAllDrawers();
    };
  }
  const btnCloseRename = document.getElementById('btn-close-rename-drawer');
  if (btnCloseRename) btnCloseRename.onclick = (e) => { e.stopPropagation(); Zen.Shell.closeAllDrawers(); };

  const btnCloseRecolor = document.getElementById('btn-close-recolor-drawer');
  if (btnCloseRecolor) btnCloseRecolor.onclick = (e) => { e.stopPropagation(); Zen.Shell.closeAllDrawers(); };

  // Title click -> rename drawer (no prompt)
  const noteTitleEl = document.getElementById('note-title');
  if (noteTitleEl) {
    noteTitleEl.onclick = (e) => {
      e.stopPropagation();
      Zen.openRenameDrawer(Zen.state.activeCatId);
    };
    noteTitleEl.onkeydown = (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        Zen.openRenameDrawer(Zen.state.activeCatId);
      }
    };
    noteTitleEl.setAttribute('tabindex', '0');
    noteTitleEl.setAttribute('role', 'button');
  }

  // Markdown help — normal + unlocked secret
  const mdHelpBtn = document.getElementById('btn-md-help');
  const mdHelpPopover = document.getElementById('md-help-popover');
  if (mdHelpBtn && mdHelpPopover) {
    mdHelpBtn.onclick = (e) => {
      e.stopPropagation();
      const curCat = Zen.state.categories.find((c) => c.id === Zen.state.activeCatId);
      if (!curCat) return;
      const ok = curCat.type === 'normal' ||
        (curCat.type === 'secret' && Zen.state.unlockedSecretCatIds.has(curCat.id));
      if (!ok) return;
      Zen.Shell.closeAllDrawers();
      mdHelpPopover.classList.toggle('hidden');
    };
  }

  // Notify permission chip
  const btnNotify = document.getElementById('btn-enable-notify');
  if (btnNotify) {
    btnNotify.onclick = async (e) => {
      e.stopPropagation();
      const ok = await Zen.requestNotifyPermission();
      Zen.showToast(ok ? '已开启到期通知' : '通知权限未授予');
      if (ok) Zen.scheduleDueChecks();
    };
  }

  // Global keyboard
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      Zen.Shell.closeAllDrawers();
      const imgModal = document.getElementById('image-modal');
      if (imgModal) imgModal.classList.add('hidden');
      document.getElementById('new-todo-inline-row')?.remove();
      document.getElementById('new-timeline-inline-box')?.remove();
      document.querySelectorAll('.zen-editor-box').forEach((box) => {
        if (box.id === 'new-todo-inline-row' || box.id === 'new-timeline-inline-box') return;
        // cancel in-place edit by re-render
      });
    }

    // Ctrl+Z undo (when not in field)
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && !e.shiftKey) {
      const tag = (e.target && e.target.tagName) || '';
      const editable = e.target && (e.target.isContentEditable || tag === 'INPUT' || tag === 'TEXTAREA');
      if (!editable && Zen._undoStack.length) {
        e.preventDefault();
        Zen.runUndo();
        const cat = Zen.state.categories.find((c) => c.id === Zen.state.activeCatId);
        if (cat) Zen.renderContent(cat);
        Zen.renderTabs();
      }
    }

    // Ctrl+N new item
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      const curCat = Zen.state.categories.find((c) => c.id === Zen.state.activeCatId);
      const container = document.querySelector('#zen-content-area .zen-scroll');
      if (curCat && curCat.type === 'todo' && container) Zen.Todo.showNewTodoCard(container, curCat);
      else if (curCat && curCat.type === 'timeline' && container) {
        const todoCategories = Zen.state.categories.filter((c) => c.type === 'todo');
        Zen.Timeline.showNewTimelineCard(container, curCat, todoCategories);
      } else if (curCat && (curCat.type === 'normal' || (curCat.type === 'secret' && Zen.state.unlockedSecretCatIds.has(curCat.id)))) {
        const editor = document.querySelector('.rich-editor');
        if (editor) {
          editor.focus();
          document.execCommand('insertParagraph');
        }
      }
    }

    // Alt+[ / Alt+] tab switch
    if (e.altKey && (e.key === '[' || e.key === ']')) {
      e.preventDefault();
      Zen.Shell.focusTabByOffset(e.key === ']' ? 1 : -1);
    }
  });

  // Expose close helpers used by grab-handle onclick in HTML
  window.closeNewTabPopover = () => Zen.closeNewTabPopover();
  window.closeDeleteTabDrawer = () => Zen.closeDeleteTabDrawer();
  window.closeTabContextMenu = () => Zen.closeTabContextMenu();
  window.closeTodoContextMenu = () => Zen.Todo.closeTodoContextMenu();
  window.closeRenameDrawer = () => Zen.Shell.closeAllDrawers();
  window.closeRecolorDrawer = () => Zen.Shell.closeAllDrawers();
};

Zen.onRemoteCategoriesUpdate = async function onRemoteCategoriesUpdate() {
  const cats = await Zen.Storage.loadCategories();
  Zen.state.categories = cats;
  const still = cats.find((c) => c.id === Zen.state.activeCatId);
  if (!still) Zen.state.activeCatId = cats[0]?.id;
  Zen.renderTabs();
  const cat = cats.find((c) => c.id === Zen.state.activeCatId);
  if (cat) {
    Zen.Shell.applyTheme(cat.theme || Zen.PALETTES[0], cat);
    Zen.updateHeaderButtons(cat);
    Zen.renderContent(cat, { scrollTop: Zen.getScrollPreserve() });
  }
  Zen.showToast('已同步其他窗口的更改');
};

Zen.boot = async function boot() {
  Zen.state.selectedNewTabColor = Zen.PALETTES[4].tabColor;
  Zen.state.selectedNewTabTheme = Zen.PALETTES[4];

  await Zen.Storage.openDb();
  Zen.Storage.initSync();
  Zen.state.categories = await Zen.Storage.loadCategories();

  const savedActive = Zen.Storage.getActiveCatId(Zen.state.categories[0]?.id);
  const startId = Zen.state.categories.some((c) => c.id === savedActive)
    ? savedActive
    : Zen.state.categories[0]?.id;

  Zen.bindUI();
  if (startId) Zen.switchTab(startId);

  Zen.scheduleDueChecks();
};

// Auto-start
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => Zen.boot());
} else {
  Zen.boot();
}
