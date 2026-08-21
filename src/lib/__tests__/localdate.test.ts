import { describe, it, expect } from 'vitest';
import { toLocalDateStr, toLocalTimeStr, todayLocalDateStr } from '../localdate';

describe('toLocalDateStr', () => {
  it('用本地字段而非 UTC', () => {
    // 本地时间 2026-08-22 01:30。在 UTC+8 下 toISOString() 会给出 2026-08-21，
    // 这正是原先「今天」被选在昨天的原因。
    const d = new Date(2026, 7, 22, 1, 30, 0);
    expect(toLocalDateStr(d)).toBe('2026-08-22');
    expect(d.getDate()).toBe(22);
  });

  it('月与日补足两位', () => {
    expect(toLocalDateStr(new Date(2026, 0, 5))).toBe('2026-01-05');
    expect(toLocalDateStr(new Date(2026, 11, 31))).toBe('2026-12-31');
  });

  it('午夜与一天的最后一分钟都落在同一天', () => {
    expect(toLocalDateStr(new Date(2026, 7, 22, 0, 0, 0))).toBe('2026-08-22');
    expect(toLocalDateStr(new Date(2026, 7, 22, 23, 59, 59))).toBe('2026-08-22');
  });

  it('结果与本地时区无关地保持自洽', () => {
    // 无论测试机在哪个时区，用本地字段构造再用本地字段读出必须一致
    for (const hour of [0, 1, 7, 8, 12, 23]) {
      const d = new Date(2026, 7, 22, hour);
      expect(toLocalDateStr(d)).toBe('2026-08-22');
    }
  });

  it('闰年 2 月 29 日', () => {
    expect(toLocalDateStr(new Date(2028, 1, 29))).toBe('2028-02-29');
  });
});

describe('toLocalTimeStr', () => {
  it('补足两位', () => {
    expect(toLocalTimeStr(new Date(2026, 7, 22, 9, 5))).toBe('09:05');
    expect(toLocalTimeStr(new Date(2026, 7, 22, 18, 0))).toBe('18:00');
    expect(toLocalTimeStr(new Date(2026, 7, 22, 0, 0))).toBe('00:00');
  });
});

describe('todayLocalDateStr', () => {
  it('接受注入的当前时间以便测试', () => {
    expect(todayLocalDateStr(new Date(2026, 7, 22, 3, 0))).toBe('2026-08-22');
  });

  it('不传参时返回一个合法的 YYYY-MM-DD', () => {
    expect(todayLocalDateStr()).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });
});
