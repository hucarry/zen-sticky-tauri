/* Zen Sticky — rich memo editor, selection bubble, image paste via IDB */
window.Zen = window.Zen || {};

Zen.Editor = (function () {
  function qs(id) { return document.getElementById(id); }

  function handleBlockMarkdown(editor, e) {
    if (e.key !== ' ' && e.key !== 'Enter') return;
    const selection = window.getSelection();
    if (!selection || !selection.rangeCount) return;
    const range = selection.getRangeAt(0);
    const node = range.startContainer;

    if (e.key === ' ' && node.nodeType === Node.TEXT_NODE) {
      const text = node.textContent.substring(0, range.startOffset).trim();
      const map = {
        '#': () => document.execCommand('formatBlock', false, '<h2>'),
        '##': () => document.execCommand('formatBlock', false, '<h3>'),
        '-': () => document.execCommand('insertUnorderedList'),
        '*': () => document.execCommand('insertUnorderedList'),
        '1.': () => document.execCommand('insertOrderedList'),
        '>': () => document.execCommand('formatBlock', false, '<blockquote>')
      };
      if (map[text]) {
        e.preventDefault();
        node.textContent = node.textContent.substring(range.startOffset);
        map[text]();
      }
    }

    if (e.key === 'Enter' && node.nodeType === Node.TEXT_NODE) {
      const text = node.textContent.trim();
      if (text === '---' || text === '***') {
        e.preventDefault();
        node.textContent = '';
        document.execCommand('insertHorizontalRule');
      }
    }
  }

  function replaceTextWithHtml(node, start, end, html) {
    const text = node.textContent;
    const before = text.substring(0, start);
    const after = text.substring(end);
    const parent = node.parentNode;
    const span = document.createElement('span');
    span.innerHTML = html;
    const frag = document.createDocumentFragment();
    if (before) frag.appendChild(document.createTextNode(before));
    let lastNode = null;
    while (span.firstChild) {
      lastNode = span.firstChild;
      frag.appendChild(lastNode);
    }
    if (after) frag.appendChild(document.createTextNode(after));
    parent.replaceChild(frag, node);
    if (lastNode) {
      const newRange = document.createRange();
      const sel = window.getSelection();
      newRange.setStartAfter(lastNode);
      newRange.collapse(true);
      sel.removeAllRanges();
      sel.addRange(newRange);
    }
  }

  function handleInlineMarkdown() {
    const selection = window.getSelection();
    if (!selection || !selection.rangeCount) return;
    const range = selection.getRangeAt(0);
    const node = range.startContainer;
    if (node.nodeType !== Node.TEXT_NODE) return;
    const text = node.textContent;
    const offset = range.startOffset;

    const boldMatch = text.substring(0, offset).match(/\*\*([^*]+)\*\*$/);
    if (boldMatch) {
      replaceTextWithHtml(node, offset - boldMatch[0].length, offset, `<b>${boldMatch[1]}</b>&nbsp;`);
      return;
    }
    const strikeMatch = text.substring(0, offset).match(/~~([^~]+)~~$/);
    if (strikeMatch) {
      replaceTextWithHtml(node, offset - strikeMatch[0].length, offset, `<s>${strikeMatch[1]}</s>&nbsp;`);
      return;
    }
    const codeMatch = text.substring(0, offset).match(/`([^`]+)`$/);
    if (codeMatch) {
      replaceTextWithHtml(node, offset - codeMatch[0].length, offset, `<code class="bg-black/5 text-[10.5px] font-mono px-1 py-0.2 rounded text-rose-600">${codeMatch[1]}</code>&nbsp;`);
      return;
    }
    const italicMatch = text.substring(0, offset).match(/(^|[^*])\*([^*]+)\*$/);
    if (italicMatch && !text.substring(0, offset).endsWith('**')) {
      const prefix = italicMatch[1];
      const content = italicMatch[2];
      const matchStart = offset - italicMatch[0].length + prefix.length;
      replaceTextWithHtml(node, matchStart, offset, `<i>${content}</i>&nbsp;`);
    }
  }

  async function insertImageAtCursor(dataUrl) {
    let imageId = null;
    try {
      imageId = await Zen.Storage.saveImageBlob(dataUrl);
    } catch (e) { /* fallback inline */ }

    const src = dataUrl;
    const idAttr = imageId ? ` data-image-id="${imageId}"` : '';
    const imgHtml = `<img src="${src}"${idAttr} class="max-w-full rounded-md my-1 shadow-xs border border-black/5" title="点击放大预览"/><div><br></div>`;
    document.execCommand('insertHTML', false, imgHtml);
    return imageId;
  }

  function updateStats(text) {
    const chars = (text || '').trim().length;
    Zen.Shell.setFooterStats(`📝 ${chars} 字 (已保存)`);
  }

  function syncActiveMemo() {
    const editor = document.querySelector('.rich-editor');
    const cat = Zen.state && Zen.state.categories.find((c) => c.id === Zen.state.activeCatId);
    if (editor && cat) {
      cat.memoHtml = editor.innerHTML;
      Zen.save();
      updateStats(editor.innerText);
    }
  }

  async function mountMemo(container, cat) {
    const wrap = document.createElement('div');
    wrap.className = 'flex-1 flex flex-col px-2.5 py-1.5 overflow-hidden relative';

    const editor = document.createElement('div');
    editor.contentEditable = 'true';
    editor.className = 'rich-editor flex-1 w-full text-[12px] leading-relaxed focus:outline-none overflow-y-auto zen-scroll';
    editor.setAttribute('data-placeholder', '输入文字，支持即时 Markdown (# 标题, - 列表, **粗体**)...\n按 Ctrl+V 粘贴截图。');
    editor.setAttribute('role', 'textbox');
    editor.setAttribute('aria-multiline', 'true');
    editor.setAttribute('aria-label', cat.name + ' 记事编辑区');

    const html = await Zen.Storage.hydrateMemoHtml(cat.memoHtml || '<div></div>');
    editor.innerHTML = html;

    wrap.appendChild(editor);
    container.appendChild(wrap);
    updateStats(editor.innerText);

    editor.addEventListener('input', () => {
      handleInlineMarkdown();
      cat.memoHtml = editor.innerHTML;
      Zen.save();
      updateStats(editor.innerText);
    });

    editor.addEventListener('keydown', (e) => handleBlockMarkdown(editor, e));

    editor.addEventListener('paste', async (e) => {
      const clipboard = e.clipboardData || window.clipboardData;
      if (!clipboard) return;
      const items = clipboard.items;
      for (let i = 0; i < items.length; i++) {
        if (items[i].type.indexOf('image') !== -1) {
          e.preventDefault();
          const file = items[i].getAsFile();
          const reader = new FileReader();
          reader.onload = async (event) => {
            await insertImageAtCursor(event.target.result);
            cat.memoHtml = editor.innerHTML;
            Zen.save();
            Zen.showToast('图片已保存');
          };
          reader.readAsDataURL(file);
          return;
        }
      }
    });

    editor.addEventListener('click', (e) => {
      if (e.target.tagName === 'IMG') Zen.openImageModal(e.target.src);
    });
  }

  function setupBubbleBar() {
    const bubbleBar = qs('selection-bubble-bar');
    if (!bubbleBar) return;

    function hideBubble() {
      bubbleBar.classList.remove('opacity-100', 'pointer-events-auto');
      bubbleBar.classList.add('opacity-0', 'pointer-events-none');
      setTimeout(() => {
        if (bubbleBar.classList.contains('opacity-0')) bubbleBar.classList.add('hidden');
      }, 150);
    }
    function showBubble() {
      bubbleBar.classList.remove('hidden', 'opacity-0', 'pointer-events-none');
      bubbleBar.classList.add('opacity-100', 'pointer-events-auto');
    }

    document.addEventListener('selectionchange', () => {
      const selection = window.getSelection();
      if (!selection || selection.isCollapsed || !selection.toString().trim()) {
        hideBubble();
        return;
      }
      const range = selection.getRangeAt(0);
      const rect = range.getBoundingClientRect();
      const editor = document.querySelector('.rich-editor');
      if (editor && editor.contains(range.commonAncestorContainer)) {
        bubbleBar.style.left = `${rect.left + rect.width / 2}px`;
        bubbleBar.style.top = `${rect.top - 6}px`;
        showBubble();
      } else {
        hideBubble();
      }
    });

    const bind = (id, fn) => {
      const el = qs(id);
      if (el) el.onmousedown = (e) => { e.preventDefault(); fn(); syncActiveMemo(); };
    };
    bind('fb-bold', () => document.execCommand('bold'));
    bind('fb-italic', () => document.execCommand('italic'));
    bind('fb-underline', () => document.execCommand('underline'));
    bind('fb-strike', () => document.execCommand('strikeThrough'));
    bind('fb-size-sm', () => document.execCommand('fontSize', false, '2'));
    bind('fb-size-md', () => document.execCommand('fontSize', false, '3'));
    bind('fb-size-lg', () => document.execCommand('fontSize', false, '4'));
    bind('fb-highlight', () => document.execCommand('hiliteColor', false, '#fef08a'));

    const fbWavy = qs('fb-wavy');
    if (fbWavy) {
      fbWavy.onmousedown = (e) => {
        e.preventDefault();
        const sel = window.getSelection();
        if (sel && !sel.isCollapsed) {
          const range = sel.getRangeAt(0);
          const u = document.createElement('u');
          u.className = 'wavy-underline';
          try {
            u.appendChild(range.extractContents());
            range.insertNode(u);
          } catch (err) {
            document.execCommand('underline');
          }
          syncActiveMemo();
        }
      };
    }
  }

  function setupImageModal() {
    const imgModal = qs('image-modal');
    const modalImg = qs('modal-img-preview');
    Zen.openImageModal = function (src) {
      if (modalImg && imgModal) {
        modalImg.src = src;
        imgModal.classList.remove('hidden');
      }
    };
    const btnClose = qs('btn-close-img-modal');
    if (btnClose && imgModal) btnClose.onclick = () => imgModal.classList.add('hidden');
    if (imgModal) imgModal.onclick = (e) => { if (e.target === imgModal) imgModal.classList.add('hidden'); };
  }

  return {
    mountMemo,
    setupBubbleBar,
    setupImageModal,
    syncActiveMemo,
    updateStats,
    insertImageAtCursor
  };
})();
