import { describe, it, expect } from 'vitest';
import {
  toLocalDateStr,
  toLocalTimeStr,
  todayLocalDateStr,
  formatSmartDue,
} from '../localdate';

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

describe('formatSmartDue', () => {
  // 周六中午，用来固定「今日/明日/昨日」的判定基准
  const now = new Date(2026, 7, 22, 12, 0);

  it('用中文，和后端 datetime::format_smart 对齐', () => {
    // 修复前这里返回 today / tomorrow / yesterday，同一个中文界面里
    // 待办列表显示英文、时间轴显示中文
    expect(formatSmartDue('2026-08-22T18:00', now)).toBe('今日 18:00');
    expect(formatSmartDue('2026-08-23T09:30', now)).toBe('明日 09:30');
    expect(formatSmartDue('2026-08-21T23:05', now)).toBe('昨日 23:05');
  });

  it('同年内的其他日期用「M月D日」', () => {
    expect(formatSmartDue('2026-12-31T08:00', now)).toBe('12月31日 08:00');
    expect(formatSmartDue('2026-01-05T08:00', now)).toBe('1月5日 08:00');
  });

  it('跨年时带上年份', () => {
    expect(formatSmartDue('2027-01-01T09:00', now)).toBe('2027-01-01 09:00');
    expect(formatSmartDue('2025-03-04T09:00', now)).toBe('2025-03-04 09:00');
  });

  it('时分补零', () => {
    expect(formatSmartDue('2026-08-22T09:05', now)).toBe('今日 09:05');
  });

  it('空值与非法输入返回空串，不显示 Invalid Date', () => {
    expect(formatSmartDue(null, now)).toBe('');
    expect(formatSmartDue('', now)).toBe('');
    expect(formatSmartDue('不是时间', now)).toBe('');
  });

  it('跨月跨年边界按本地日历判定', () => {
    const newYearEve = new Date(2026, 11, 31, 22, 0);
    expect(formatSmartDue('2027-01-01T00:30', newYearEve)).toBe('明日 00:30');
    expect(formatSmartDue('2026-12-30T22:00', newYearEve)).toBe('昨日 22:00');
  });
});
