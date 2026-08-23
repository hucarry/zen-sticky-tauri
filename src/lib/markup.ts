/**
 * 行内标记渲染。
 *
 * 这里是全前端唯一一份实现。此前 TodoView 与 MemoView 各写了一套正则：
 * TodoView 转义了 HTML，MemoView 没有 —— 于是备忘正文成了 v-html 的注入点。
 * 规则一旦分家就会漂移，所以合并到这里，并用测试把行为钉住。
 *
 * 后端 src-tauri/src/markup.rs 有一份等价且已测试的 Rust 实现，但它没有暴露成
 * Tauri 命令。长远应该改为调后端，届时本模块的测试可以直接当作契约用。
 */

/** 转义顺序很关键：& 必须最先替换，否则会二次转义后续生成的实体。 */
export function escapeHtml(raw: string): string {
  return raw.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

/**
 * 行内标记规则。顺序有意义：长标记必须排在它的前缀短标记之前，
 * 否则 `**粗体**` 会先被 `*斜体*` 规则啃掉一半。
 */
const INLINE_RULES: ReadonlyArray<readonly [RegExp, string]> = [
  [/\*\*(.+?)\*\*/g, '<b>$1</b>'],
  [/~~(.+?)~~/g, '<s>$1</s>'],
  [/\+\+(.+?)\+\+/g, '<u>$1</u>'],
  [/~(.+?)~/g, '<u class="wavy-underline">$1</u>'],
  [/\*(.+?)\*/g, '<i>$1</i>'],
  [/`(.+?)`/g, '<code class="inline-code">$1</code>'],
];

/**
 * 对**已转义**的文本套用行内标记。
 *
 * 全部使用惰性量词：贪婪匹配会让一行里的两组 `**` 之间的内容被整体吞掉。
 * 生成的标签不含 `*` `~` `+` 反引号，所以后续规则不会误伤前面的产物。
 */
function renderInline(escaped: string): string {
  return INLINE_RULES.reduce(
    (acc, [pattern, replacement]) => acc.replace(pattern, replacement),
    escaped
  );
}

/** 待办条目：只有行内标记，没有块级结构。 */
export function renderTodoText(raw: string): string {
  if (!raw) return '';
  return renderInline(escapeHtml(raw));
}

/**
 * 行的块级类型。`text` 之外都是块级元素，彼此之间不需要 <br />。
 * `ul` / `ol` 的 html 只是一个 <li>，外层容器由 renderMemoText 按连续段落开合。
 */
type LineKind = 'heading' | 'quote' | 'hr' | 'ul' | 'ol' | 'text';

interface RenderedLine {
  html: string;
  kind: LineKind;
}

/** 整行只有三个及以上的 - * _，或者它们以空格分隔的写法。 */
const HR_RE = /^ *(?:-{3,}|\*{3,}|_{3,}|(?:- ){2,}-|(?:\* ){2,}\*)\s*$/;
/** 标记之后必须有空白，否则 `*斜体*` 会被当成列表项。 */
const UL_RE = /^ *[-*]\s+(.*)$/;
const OL_RE = /^ *\d{1,9}\.\s+(.*)$/;

/**
 * 块级结构在**转义之前**判定。
 * 否则 `> 引用` 里的 `>` 会先变成 `&gt;`，引用块就再也匹配不上了。
 */
function renderLine(line: string): RenderedLine {
  const heading = /^(#{1,3})\s+(.*)$/.exec(line);
  if (heading) {
    const level = heading[1].length;
    return {
      html: `<h${level}>${renderInline(escapeHtml(heading[2]))}</h${level}>`,
      kind: 'heading',
    };
  }

  const quote = /^>\s?(.*)$/.exec(line);
  if (quote) {
    return {
      html: `<blockquote>${renderInline(escapeHtml(quote[1]))}</blockquote>`,
      kind: 'quote',
    };
  }

  // 分隔线必须排在列表之前判定：`- - -` 两条规则都能匹配，它应该是一条线。
  if (HR_RE.test(line)) {
    return { html: '<hr />', kind: 'hr' };
  }

  const unordered = UL_RE.exec(line);
  if (unordered) {
    return { html: `<li>${renderInline(escapeHtml(unordered[1]))}</li>`, kind: 'ul' };
  }

  const ordered = OL_RE.exec(line);
  if (ordered) {
    return { html: `<li>${renderInline(escapeHtml(ordered[1]))}</li>`, kind: 'ol' };
  }

  return { html: renderInline(escapeHtml(line)), kind: 'text' };
}

/**
 * 备忘正文：块级结构 + 行内标记，普通行之间用 <br /> 连接。
 *
 * 连续的同类列表行合并进同一个 <ul>/<ol>：逐行各包一层容器的话，浏览器会把每一项
 * 当成独立列表，项与项之间多出外边距，有序号还会每行重新从 1 数起。
 */
export function renderMemoText(raw: string): string {
  if (!raw) return '';
  const lines = raw.split('\n').map(renderLine);

  let html = '';
  let openList: 'ul' | 'ol' | null = null;

  lines.forEach((cur, i) => {
    if (cur.kind === 'ul' || cur.kind === 'ol') {
      if (openList !== cur.kind) {
        if (openList) html += `</${openList}>`;
        html += `<${cur.kind}>`;
        openList = cur.kind;
      }
      html += cur.html;
      return;
    }

    if (openList) {
      html += `</${openList}>`;
      openList = null;
    }

    // 标题、引用、分隔线、列表本身就是块级元素，两侧再加 <br /> 会多出一个空行。
    if (i > 0 && lines[i - 1].kind === 'text' && cur.kind === 'text') html += '<br />';
    html += cur.html;
  });

  if (openList) html += `</${openList}>`;
  return html;
}

/**
 * 将 contenteditable 中的 HTML DOM 结构无损还原为 Markdown 行内标记。
 */
export function domToMarkdown(root: HTMLElement | null): string {
  if (!root) return '';

  function walk(node: Node): string {
    if (node.nodeType === Node.TEXT_NODE) {
      return node.textContent || '';
    }
    if (node.nodeType === Node.ELEMENT_NODE) {
      const el = node as HTMLElement;
      const tag = el.tagName.toLowerCase();
      if (tag === 'br') return '\n';

      let inner = '';
      for (const child of Array.from(el.childNodes)) {
        inner += walk(child);
      }

      if (tag === 'b' || tag === 'strong') return `**${inner}**`;
      if (tag === 'i' || tag === 'em') return `*${inner}*`;
      if (tag === 'u') {
        if (el.classList.contains('wavy-underline')) return `~${inner}~`;
        return `++${inner}++`;
      }
      if (el.classList.contains('wavy-underline')) return `~${inner}~`;
      if (tag === 's' || tag === 'del' || tag === 'strike') return `~~${inner}~~`;
      if (tag === 'code' || el.classList.contains('inline-code')) return `\`${inner}\``;
      if (tag === 'div' || tag === 'p') return inner ? `\n${inner}` : '';
      return inner;
    }
    return '';
  }

  let result = '';
  for (const child of Array.from(root.childNodes)) {
    result += walk(child);
  }
  // 换行压成空格：调用方只有待办条目与子任务，它们都是单行文本，粘贴进来的多行内容
  // 必须收成一行。备忘正文不经过这里 —— MemoView 用的是 textarea，本身就是纯文本。
  return result.trim().replace(/\n+/g, ' ');
}
