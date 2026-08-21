/* Zen Sticky — window shell: drag, resize, pin, crown dial, theme, drawers chrome */
window.Zen = window.Zen || {};

Zen.Shell = (function () {
  let isPinned = false;
  let isDragging = false;
  let isResizing = false;
  let dialDragging = false;

  function qs(id) { return document.getElementById(id); }

  function applyTheme(theme, cat) {
    const stickyNote = qs('sticky-note');
    const noteTitle = qs('note-title');
    const typePill = qs('category-type-pill');
    const footer = stickyNote && stickyNote.querySelector('.zen-footer');
    if (!stickyNote || !noteTitle || !typePill) return;

    const t = theme || Zen.PALETTES[0];
    stickyNote.style.backgroundColor = t.bg;
    stickyNote.style.borderColor = t.border;
    stickyNote.style.color = t.text || '';
    noteTitle.innerText = cat.name;

    const meta = Zen.TYPE_META[cat.type] || Zen.TYPE_META.normal;
    typePill.innerText = cat.type === 'secret' ? '🔒 私密' : meta.label;

    stickyNote.classList.toggle('zen-dark', !!t.isDark);
    document.documentElement.classList.toggle('zen-dark-active', !!t.isDark);

    if (t.isDark) {
      typePill.className = 'text-[8.5px] font-bold px-1 py-0.5 rounded bg-slate-700 text-slate-200 flex-shrink-0 whitespace-nowrap';
      noteTitle.classList.add('text-white');
      noteTitle.classList.remove('text-slate-800');
    } else if (cat.type === 'secret') {
      typePill.className = 'text-[8.5px] font-bold px-1 py-0.5 rounded bg-rose-100 text-rose-700 flex-shrink-0 whitespace-nowrap';
      noteTitle.classList.remove('text-white');
      noteTitle.classList.add('text-slate-800');
    } else {
      typePill.className = 'text-[8.5px] font-semibold px-1 py-0.5 rounded bg-slate-100 text-slate-500 flex-shrink-0 whitespace-nowrap';
      noteTitle.classList.remove('text-white');
      noteTitle.classList.add('text-slate-800');
    }

    if (footer) {
      footer.classList.toggle('border-white/10', !!t.isDark);
      footer.classList.toggle('text-slate-400', !t.isDark);
      footer.classList.toggle('text-slate-400', true);
    }
  }

  function updateWatchCrownPhysics() {
    const scrollArea = qs('sidebar-tabs-scroll');
    if (!scrollArea) return;
    const clientH = scrollArea.clientHeight;
    const scrollH = scrollArea.scrollHeight;
    const isOverflowing = scrollH > clientH + 2;
    const dialContainer = qs('sidebar-tabs-container');
    const tabs = scrollArea.querySelectorAll('.zen-tab');
    const centerY = clientH / 2;

    if (dialContainer) dialContainer.classList.toggle('has-overflow', isOverflowing);

    if (!isOverflowing) {
      tabs.forEach((tab) => {
        tab.style.transform = '';
        tab.style.opacity = '1';
      });
      scrollArea.style.maskImage = 'none';
      scrollArea.style.webkitMaskImage = 'none';
      return;
    }

    scrollArea.style.maskImage = 'linear-gradient(to bottom, transparent 0%, black 20px, black calc(100% - 20px), transparent 100%)';
    scrollArea.style.webkitMaskImage = 'linear-gradient(to bottom, transparent 0%, black 20px, black calc(100% - 20px), transparent 100%)';

    tabs.forEach((tab) => {
      const tabMid = tab.offsetTop + tab.offsetHeight / 2 - scrollArea.scrollTop;
      const distFromCenter = tabMid - centerY;
      const normalized = distFromCenter / (clientH * 0.48);
      const clampedNorm = Math.max(-1.35, Math.min(1.35, normalized));
      const absNorm = Math.abs(clampedNorm);
      const scale = Math.max(0.68, 1.12 - Math.pow(absNorm, 1.35) * 0.42);
      const opacity = Math.max(0.35, 1.0 - Math.pow(absNorm, 1.3) * 0.62);
      const tx = -Math.cos(clampedNorm * Math.PI * 0.38) * 5;
      const rotX = clampedNorm * 26;
      const isActive = tab.classList.contains('zen-tab-active');
      const activeMultiplier = isActive ? 1.06 : 1.0;
      tab.style.transform = `perspective(320px) translateX(${tx}px) rotateX(${-rotX}deg) scale(${scale * activeMultiplier})`;
      tab.style.opacity = `${opacity}`;
      tab.style.transformOrigin = 'right center';
    });
  }

  function centerTabInWatchDial(tabEl) {
    const scrollArea = qs('sidebar-tabs-scroll');
    if (!scrollArea || !tabEl) return;
    const targetY = tabEl.offsetTop - scrollArea.clientHeight / 2 + tabEl.offsetHeight / 2;
    scrollArea.scrollTo({ top: targetY, behavior: 'smooth' });
  }

  function getTabTypeIcon(type) {
    if (type === 'todo') {
      return `<svg style="width: 10.5px; height: 10.5px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M9 11l3 3L22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>`;
    }
    if (type === 'timeline') {
      return `<svg style="width: 10.5px; height: 10.5px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 14"/></svg>`;
    }
    if (type === 'secret') {
      return `<svg style="width: 10px; height: 10px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="11" width="18" height="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>`;
    }
    return `<svg style="width: 10.5px; height: 10.5px;" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>`;
  }

  function getTabShortName(name) {
    if (!name) return '便签';
    const clean = name.trim();
    if (clean === '日程时间轴') return '时间';
    if (clean === '工作笔记') return '笔记';
    if (clean === '私密备忘') return '私密';
    if (clean.length <= 2) return clean;
    return clean.slice(0, 2);
  }

  function closeAllDrawers() {
    ['new-tab-popover', 'delete-tab-drawer', 'tab-context-menu', 'todo-context-menu', 'rename-tab-drawer', 'recolor-tab-drawer', 'time-picker-drawer', 'timeline-edit-drawer'].forEach((id) => {
      const el = qs(id);
      if (!el) return;
      el.classList.remove('drawer-open', 'popover-open');
    });
    const md = qs('md-help-popover');
    if (md) md.classList.add('hidden');
  }

  function openDrawer(id, openClass = 'drawer-open') {
    closeAllDrawers();
    const el = qs(id);
    if (el) el.classList.add(openClass);
  }

  function setupDial() {
    const dialContainer = qs('sidebar-tabs-container');
    const dialScroll = qs('sidebar-tabs-scroll');
    if (!dialContainer || !dialScroll) return;

    const hint = qs('zen-tab-hint');
    if (hint && !sessionStorage.getItem('zen-tab-hint-seen')) {
      requestAnimationFrame(() => {
        if (dialScroll.scrollHeight <= dialScroll.clientHeight + 2) return;
        hint.classList.add('is-visible');
        window.setTimeout(() => hint.classList.remove('is-visible'), 3600);
      });
      sessionStorage.setItem('zen-tab-hint-seen', '1');
    }

    dialContainer.addEventListener('wheel', (e) => {
      e.preventDefault();
      dialScroll.scrollTop += e.deltaY * 0.7;
      updateWatchCrownPhysics();
      if (hint) hint.classList.remove('is-visible');
    }, { passive: false });

    dialScroll.addEventListener('scroll', () => updateWatchCrownPhysics());

    let dialStartY = 0;
    let dialScrollTopStart = 0;
    dialContainer.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      if (e.target.closest('button') && !e.target.closest('.zen-tab')) return;
      dialDragging = true;
      dialStartY = e.clientY;
      dialScrollTopStart = dialScroll.scrollTop;
    });
    window.addEventListener('mousemove', (e) => {
      if (!dialDragging) return;
      dialScroll.scrollTop = dialScrollTopStart - (e.clientY - dialStartY);
      updateWatchCrownPhysics();
    });
    window.addEventListener('mouseup', () => { dialDragging = false; });
  }

  function setupDragResize() {
    const container = qs('main-container');
    const header = qs('note-header');
    const stickyNote = qs('sticky-note');
    const resizeHandle = qs('resize-handle');
    let dragStartX, dragStartY, initialLeft, initialTop;
    let startW, startH, startX, startY;

    if (header && container) {
      header.onmousedown = (e) => {
        if (e.target.closest('button') || e.target.closest('input') || e.target.closest('a')) return;
        isDragging = true;
        dragStartX = e.clientX;
        dragStartY = e.clientY;
        const rect = container.getBoundingClientRect();
        initialLeft = rect.left;
        initialTop = rect.top;
        container.style.position = 'fixed';
        container.style.left = initialLeft + 'px';
        container.style.top = initialTop + 'px';
        container.style.margin = '0';
      };
      window.addEventListener('mousemove', (e) => {
        if (!isDragging) return;
        container.style.left = (initialLeft + (e.clientX - dragStartX)) + 'px';
        container.style.top = (initialTop + (e.clientY - dragStartY)) + 'px';
      });
      window.addEventListener('mouseup', () => { isDragging = false; });
    }

    if (resizeHandle && stickyNote) {
      resizeHandle.onmousedown = (e) => {
        e.stopPropagation();
        isResizing = true;
        startX = e.clientX;
        startY = e.clientY;
        startW = stickyNote.offsetWidth;
        startH = stickyNote.offsetHeight;
      };
      window.addEventListener('mousemove', (e) => {
        if (!isResizing) return;
        const newW = Math.max(220, Math.min(550, startW + (e.clientX - startX)));
        const newH = Math.max(260, Math.min(700, startH + (e.clientY - startY)));
        stickyNote.style.width = newW + 'px';
        stickyNote.style.minHeight = newH + 'px';
        stickyNote.style.maxHeight = newH + 'px';
        requestAnimationFrame(updateWatchCrownPhysics);
      });
      window.addEventListener('mouseup', () => { isResizing = false; });
    }
  }

  function setupPin() {
    const btnPin = qs('btn-pin');
    const pinIcon = qs('pin-icon');
    if (!btnPin || !pinIcon) return;
    btnPin.onclick = function () {
      isPinned = !isPinned;
      this.setAttribute('aria-pressed', isPinned ? 'true' : 'false');
      // Shell hook: native hosts (Tauri/Electron) may expose zenShell.setAlwaysOnTop
      if (window.zenShell && typeof window.zenShell.setAlwaysOnTop === 'function') {
        try { window.zenShell.setAlwaysOnTop(isPinned); } catch (e) { /* ignore */ }
      }
      if (isPinned) {
        this.classList.add('text-blue-600', 'bg-blue-50');
        pinIcon.classList.remove('-rotate-45');
        pinIcon.classList.add('rotate-0');
        document.title = '📌 ' + (document.title.replace(/^📌\s*/, ''));
        Zen.showToast(window.zenShell ? '已系统置顶' : '已标记置顶（Web 原型；壳层可接 always-on-top）');
      } else {
        this.classList.remove('text-blue-600', 'bg-blue-50');
        pinIcon.classList.add('-rotate-45');
        pinIcon.classList.remove('rotate-0');
        document.title = document.title.replace(/^📌\s*/, '');
        Zen.showToast('取消置顶');
      }
    };
  }

  function setupNewWindow() {
    const btn = qs('btn-quick-add');
    if (!btn) return;
    btn.onclick = () => {
      const nextLeft = (window.screenX || 120) + 40;
      const nextTop = (window.screenY || 120) + 40;
      // Each window gets its own sessionStorage active-tab; data syncs via BroadcastChannel + IDB
      const newWin = window.open(
        location.href,
        '_blank',
        `width=340,height=520,left=${nextLeft},top=${nextTop},menubar=no,toolbar=no,location=no,status=no,resizable=yes`
      );
      Zen.showToast(newWin ? '已新建独立便签窗口（分窗活动标签 + 数据同步）✨' : '弹窗被拦截，请允许本页弹窗');
    };
  }

  function bindChrome() {
    setupDial();
    setupDragResize();
    setupPin();
    setupNewWindow();

    window.addEventListener('click', () => {
      closeAllDrawers();
    });

    // Prevent drawer clicks from bubbling to document close
    ['new-tab-popover', 'delete-tab-drawer', 'tab-context-menu', 'todo-context-menu', 'rename-tab-drawer', 'recolor-tab-drawer', 'time-picker-drawer', 'timeline-edit-drawer'].forEach((id) => {
      const el = qs(id);
      if (el) el.addEventListener('click', (e) => e.stopPropagation());
    });
  }

  function setFooterStats(text) {
    const el = qs('zen-footer-stats');
    if (el) el.innerText = text;
  }

  function focusTabByOffset(delta) {
    if (!Zen.state || !Zen.state.categories.length) return;
    const cats = Zen.state.categories;
    const idx = cats.findIndex((c) => c.id === Zen.state.activeCatId);
    const next = cats[(idx + delta + cats.length) % cats.length];
    if (next && typeof Zen.switchTab === 'function') Zen.switchTab(next.id);
  }

  return {
    applyTheme,
    updateWatchCrownPhysics,
    centerTabInWatchDial,
    getTabTypeIcon,
    getTabShortName,
    closeAllDrawers,
    openDrawer,
    bindChrome,
    setFooterStats,
    focusTabByOffset,
    get isPinned() { return isPinned; }
  };
})();
