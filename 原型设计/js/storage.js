/* Zen Sticky — IndexedDB + localStorage migration + multi-window sync */
window.Zen = window.Zen || {};

Zen.Storage = (function () {
  let dbPromise = null;
  let channel = null;
  let suppressBroadcast = false;

  function openDb() {
    if (dbPromise) return dbPromise;
    dbPromise = new Promise((resolve, reject) => {
      if (!window.indexedDB) {
        resolve(null);
        return;
      }
      const req = indexedDB.open(Zen.IDB_NAME, Zen.IDB_VERSION);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains('meta')) db.createObjectStore('meta');
        if (!db.objectStoreNames.contains('images')) db.createObjectStore('images');
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => resolve(null);
    });
    return dbPromise;
  }

  function idbGet(store, key) {
    return openDb().then((db) => {
      if (!db) return null;
      return new Promise((resolve) => {
        try {
          const tx = db.transaction(store, 'readonly');
          const r = tx.objectStore(store).get(key);
          r.onsuccess = () => resolve(r.result === undefined ? null : r.result);
          r.onerror = () => resolve(null);
        } catch (e) {
          resolve(null);
        }
      });
    });
  }

  function idbSet(store, key, value) {
    return openDb().then((db) => {
      if (!db) return false;
      return new Promise((resolve) => {
        try {
          const tx = db.transaction(store, 'readwrite');
          tx.objectStore(store).put(value, key);
          tx.oncomplete = () => resolve(true);
          tx.onerror = () => resolve(false);
        } catch (e) {
          resolve(false);
        }
      });
    });
  }

  function idbDelete(store, key) {
    return openDb().then((db) => {
      if (!db) return false;
      return new Promise((resolve) => {
        try {
          const tx = db.transaction(store, 'readwrite');
          tx.objectStore(store).delete(key);
          tx.oncomplete = () => resolve(true);
          tx.onerror = () => resolve(false);
        } catch (e) {
          resolve(false);
        }
      });
    });
  }

  /** Per-window id: session-scoped so each window keeps its own active tab */
  function getWindowId() {
    const KEY = 'zen_window_id';
    let id = sessionStorage.getItem(KEY);
    if (!id) {
      id = Zen.uid('win');
      sessionStorage.setItem(KEY, id);
    }
    return id;
  }

  function getActiveCatKey() {
    return `zen_active_cat_${getWindowId()}`;
  }

  function migrateCategories(raw) {
    if (!Array.isArray(raw) || raw.length === 0) return Zen.SEED_CATEGORIES();
    const cats = JSON.parse(JSON.stringify(raw));

    cats.forEach((cat) => {
      if (cat.timelineItems && (!cat.todoItems || cat.todoItems.length === 0)) {
        cat.todoItems = cat.timelineItems.map((t) => ({
          id: t.id || Zen.uid('td'),
          text: t.content || t.text || '',
          dueDatetime: t.datetime || t.dueDatetime || '',
          completed: !!t.completed,
          image: t.image || '',
          imageId: t.imageId || ''
        }));
        delete cat.timelineItems;
      }
      if (!cat.todoItems) cat.todoItems = [];
      if (!cat.timelineCategoryScope) cat.timelineCategoryScope = 'all';
      if (!cat.timelinePeriodScope) cat.timelinePeriodScope = 'day';
      if (cat.type === 'secret' && !cat.password) cat.password = '1234';
      if (typeof cat.sortOrder !== 'number') cat.sortOrder = 0;
      (cat.todoItems || []).forEach((item, idx) => {
        if (typeof item.sortOrder !== 'number') item.sortOrder = idx;
        if (!Array.isArray(item.subtasks)) item.subtasks = [];
      });
    });

    // Enforce uniqueness: keep first timeline / secret, convert extras
    const seen = { timeline: false, secret: false };
    cats.forEach((cat) => {
      if (Zen.UNIQUE_TYPES.includes(cat.type)) {
        if (seen[cat.type]) {
          cat.type = 'normal';
          if (!cat.memoHtml) cat.memoHtml = '<div></div>';
          delete cat.password;
        } else {
          seen[cat.type] = true;
        }
      }
    });

    // Do not re-seed deleted unique tabs on every load — only demote duplicates above.
    // Fresh installs get timeline/secret from SEED_CATEGORIES().

    return cats;
  }

  async function loadCategories() {
    // Prefer IndexedDB
    let fromIdb = await idbGet('meta', 'categories');
    if (Array.isArray(fromIdb) && fromIdb.length) {
      return migrateCategories(fromIdb);
    }

    // Migrate from localStorage
    const ls = localStorage.getItem(Zen.STORAGE_LS_KEY);
    if (ls) {
      try {
        const parsed = JSON.parse(ls);
        const cats = migrateCategories(parsed);
        await saveCategories(cats, { broadcast: false });
        return cats;
      } catch (e) { /* fallthrough */ }
    }

    const seed = Zen.SEED_CATEGORIES();
    await saveCategories(seed, { broadcast: false });
    return seed;
  }

  async function saveCategories(categories, opts = {}) {
    const broadcast = opts.broadcast !== false;
    const payload = JSON.parse(JSON.stringify(categories));

    const ok = await idbSet('meta', 'categories', payload);
    // Mirror to localStorage as lightweight fallback (strip huge data URLs if needed)
    try {
      const slim = JSON.parse(JSON.stringify(payload));
      slim.forEach((c) => {
        (c.todoItems || []).forEach((it) => {
          if (it.image && String(it.image).length > 2000 && it.imageId) {
            it.image = '';
          }
        });
        if (c.memoHtml && c.memoHtml.length > 400000) {
          /* keep — IDB is source of truth */
        }
      });
      localStorage.setItem(Zen.STORAGE_LS_KEY, JSON.stringify(slim));
    } catch (e) {
      try {
        localStorage.setItem(Zen.STORAGE_LS_KEY, JSON.stringify(payload));
      } catch (e2) { /* quota */ }
    }

    if (broadcast && !suppressBroadcast) {
      try {
        ensureChannel();
        channel && channel.postMessage({
          type: 'categories-updated',
          windowId: getWindowId(),
          at: Date.now()
        });
      } catch (e) { /* ignore */ }
    }
    return ok;
  }

  async function saveImageBlob(dataUrl) {
    if (!dataUrl || !String(dataUrl).startsWith('data:')) return null;
    const id = Zen.uid('img');
    await idbSet('images', id, dataUrl);
    return id;
  }

  async function getImageBlob(id) {
    if (!id) return null;
    return idbGet('images', id);
  }

  async function deleteImageBlob(id) {
    if (!id) return;
    await idbDelete('images', id);
  }

  /** Replace img data-image-id sources when rendering memo HTML */
  async function hydrateMemoHtml(html) {
    if (!html || html.indexOf('data-image-id') === -1) return html;
    const div = document.createElement('div');
    div.innerHTML = html;
    const imgs = [...div.querySelectorAll('img[data-image-id]')];
    for (const img of imgs) {
      const id = img.getAttribute('data-image-id');
      const src = await getImageBlob(id);
      if (src) img.setAttribute('src', src);
    }
    return div.innerHTML;
  }

  function getActiveCatId(fallback) {
    return sessionStorage.getItem(getActiveCatKey()) || fallback || null;
  }

  function setActiveCatId(id) {
    if (id) sessionStorage.setItem(getActiveCatKey(), id);
  }

  function ensureChannel() {
    if (channel || typeof BroadcastChannel === 'undefined') return channel;
    channel = new BroadcastChannel('zen_sticky_sync');
    channel.onmessage = (ev) => {
      const data = ev.data || {};
      if (data.type === 'categories-updated' && data.windowId !== getWindowId()) {
        if (typeof Zen.onRemoteCategoriesUpdate === 'function') {
          Zen.onRemoteCategoriesUpdate();
        }
      }
    };
    return channel;
  }

  function initSync() {
    ensureChannel();
  }

  return {
    openDb,
    loadCategories,
    saveCategories,
    migrateCategories,
    saveImageBlob,
    getImageBlob,
    deleteImageBlob,
    hydrateMemoHtml,
    getWindowId,
    getActiveCatId,
    setActiveCatId,
    initSync,
    setSuppressBroadcast(v) { suppressBroadcast = !!v; }
  };
})();
