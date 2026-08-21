import { describe, it, expect } from 'vitest';
import { escapeHtml, renderTodoText, renderMemoText } from '../markup';

describe('escapeHtml', () => {
  it('中和掉能形成标签的三个字符', () => {
    expect(escapeHtml('<b>x</b> & y')).toBe('&lt;b&gt;x&lt;/b&gt; &amp; y');
  });

  it('先转义 & 再转义尖括号，避免二次转义', () => {
    // 顺序错了会得到 &amp;lt;
    expect(escapeHtml('<')).toBe('&lt;');
    expect(escapeHtml('&lt;')).toBe('&amp;lt;');
  });
});

describe('renderTodoText', () => {
  it('渲染四种行内标记与行内代码', () => {
    expect(renderTodoText('**粗**')).toBe('<b>粗</b>');
    expect(renderTodoText('~~删~~')).toBe('<s>删</s>');
    expect(renderTodoText('++下++')).toBe('<u>下</u>');
    expect(renderTodoText('~波~')).toBe('<u class="wavy-underline">波</u>');
    expect(renderTodoText('*斜*')).toBe('<i>斜</i>');
    expect(renderTodoText('`码`')).toBe('<code class="inline-code">码</code>');
  });

  it('一行里的两组同种标记各自独立闭合', () => {
    // 贪婪量词会把中间的「和」一起吞进同一个 <b>
    expect(renderTodoText('**甲**和**乙**')).toBe('<b>甲</b>和<b>乙</b>');
    expect(renderTodoText('*甲*和*乙*')).toBe('<i>甲</i>和<i>乙</i>');
  });

  it('粗体优先于斜体，不会被 * 规则啃掉一半', () => {
    expect(renderTodoText('**粗**')).not.toContain('<i>');
  });

  it('删除线优先于波浪线', () => {
    expect(renderTodoText('~~删~~')).toBe('<s>删</s>');
  });

  it('空输入返回空串', () => {
    expect(renderTodoText('')).toBe('');
  });
});

describe('renderMemoText 的注入防护', () => {
  it('正文里的脚本标签不会成为真标签', () => {
    const out = renderMemoText('<script>alert(1)</script>');
    expect(out).not.toContain('<script');
    expect(out).toContain('&lt;script&gt;');
  });

  it('img onerror 这类无需闭合的载荷同样被中和', () => {
    // 这是修复前真实可用的载荷：导入一份备份即可注入
    const out = renderMemoText('<img src=x onerror="alert(1)">');
    expect(out).not.toContain('<img');
    expect(out).toContain('&lt;img');
  });

  it('标记内部的载荷也逃不掉', () => {
    const out = renderMemoText('**<img src=x onerror=alert(1)>**');
    expect(out).toBe('<b>&lt;img src=x onerror=alert(1)&gt;</b>');
  });

  it('待办条目走同一套转义', () => {
    expect(renderTodoText('<img src=x>')).toBe('&lt;img src=x&gt;');
  });
});

describe('renderMemoText 的块级结构', () => {
  it('支持三级标题', () => {
    expect(renderMemoText('# 一')).toBe('<h1>一</h1>');
    expect(renderMemoText('## 二')).toBe('<h2>二</h2>');
    expect(renderMemoText('### 三')).toBe('<h3>三</h3>');
  });

  it('四个井号不再是标题', () => {
    expect(renderMemoText('#### 四')).toBe('#### 四');
  });

  it('引用块在转义之前判定，否则 > 会先变成 &gt;', () => {
    expect(renderMemoText('> 引用')).toBe('<blockquote>引用</blockquote>');
  });

  it('正文里的裸尖括号仍然被转义', () => {
    expect(renderMemoText('a > b')).toBe('a &gt; b');
  });

  it('标题与引用内部仍然套用行内标记', () => {
    expect(renderMemoText('## **重点**')).toBe('<h2><b>重点</b></h2>');
  });

  it('普通行之间用 <br /> 连接', () => {
    expect(renderMemoText('甲\n乙')).toBe('甲<br />乙');
  });

  it('块级元素两侧不额外插入 <br />', () => {
    // 否则标题后面会多出一个空行
    expect(renderMemoText('# 标题\n正文')).toBe('<h1>标题</h1>正文');
    expect(renderMemoText('正文\n# 标题')).toBe('正文<h1>标题</h1>');
  });

  it('空输入返回空串', () => {
    expect(renderMemoText('')).toBe('');
  });
});
