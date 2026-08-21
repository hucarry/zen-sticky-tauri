/**
 * 本地时区的日期与时间格式化。
 *
 * 存在的理由只有一个：`toISOString()` 返回的是 UTC。
 * `new Date().toISOString().slice(0, 10)` 在 UTC+8 的 00:00–08:00 之间会给出
 * **前一天** —— 时间选择器会把「今天」选在昨天，备份文件名也会标错日期。
 * 凡是要拿「用户眼中的今天」，都必须走本地字段。
 */

const pad2 = (n: number): string => String(n).padStart(2, '0');

/** 本地时区的 YYYY-MM-DD。 */
export function toLocalDateStr(d: Date): string {
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

/** 本地时区的 HH:MM。 */
export function toLocalTimeStr(d: Date): string {
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** 今天的本地日期字符串。 */
export function todayLocalDateStr(now: Date = new Date()): string {
  return toLocalDateStr(now);
}
