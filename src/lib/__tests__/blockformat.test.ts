import { describe, it, expect } from 'vitest';
import { applyBlockPrefix } from '../blockformat';

describe('applyBlockPrefix', () => {
  it('前缀落在行首，而不是光标处', () => {
    // 这就是修复前的症状：在 abc|def 中间点「标题」得到 abc## def。
    const r = applyBlockPrefix('abcdef', 3, 3, '## ');
    expect(r.text).toBe('## abcdef');
    expect(r.selectionStart).toBe(6);
    expect(r.selectionEnd).toBe(6);
  });

  it('多行文本里只作用于光标所在的那一行', () => {
    const value = '第一行\n第二行\n第三行';
    const cursor = value.indexOf('第二行') + 1;
    const r = applyBlockPrefix(value, cursor, cursor, '- ');
    expect(r.text).toBe('第一行\n- 第二行\n第三行');
  });

  it('跨行选区逐行加前缀', () => {
    const value = '甲\n乙\n丙';
    const r = applyBlockPrefix(value, 0, value.length, '- ');
    expect(r.text).toBe('- 甲\n- 乙\n- 丙');
    expect(r.selectionStart).toBe(2);
    expect(r.selectionEnd).toBe(value.length + 6);
  });

  it('已经带同样前缀的行不再叠加', () => {
    // 连点两次不该变成 `- - 甲`。
    const once = applyBlockPrefix('甲', 0, 1, '- ');
    const twice = applyBlockPrefix(once.text, 0, once.text.length, '- ');
    expect(twice.text).toBe('- 甲');
    expect(twice.selectionStart).toBe(0);
  });

  it('跨行选区里已带前缀的行被跳过，位移只算真正加上的部分', () => {
    const value = '- 甲\n乙';
    const r = applyBlockPrefix(value, 0, value.length, '- ');
    expect(r.text).toBe('- 甲\n- 乙');
    expect(r.selectionStart).toBe(0);
    expect(r.selectionEnd).toBe(value.length + 2);
  });

  it('文本开头就是换行时仍然从 0 起算', () => {
    const r = applyBlockPrefix('\n甲', 0, 0, '> ');
    expect(r.text).toBe('> \n甲');
  });

  it('空行也能加前缀，光标落到前缀之后', () => {
    const r = applyBlockPrefix('', 0, 0, '## ');
    expect(r.text).toBe('## ');
    expect(r.selectionStart).toBe(3);
  });
});
