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

/** 按本地日历加减天数。不用加减毫秒 —— 那在夏令时切换的那天会差一小时。 */
function shiftDays(base: Date, days: number): Date {
  const d = new Date(base);
  d.setDate(d.getDate() + days);
  return d;
}

/**
 * 截止时间的短标签，规则逐条对齐后端 `datetime::format_smart`。
 *
 * 此前这份逻辑写在 TodoView 里并返回 today / tomorrow / yesterday —— 同一个中文
 * 界面里待办列表显示英文、时间轴显示后端给的「今日/明日」。两份实现分家就会漂移，
 * 所以挪进这里并用测试钉住。
 */
export function formatSmartDue(due: string | null, now: Date = new Date()): string {
  if (!due) return '';
  const d = new Date(due);
  if (Number.isNaN(d.getTime())) return '';

  const clock = toLocalTimeStr(d);
  const day = toLocalDateStr(d);

  if (day === toLocalDateStr(now)) return `今日 ${clock}`;
  if (day === toLocalDateStr(shiftDays(now, 1))) return `明日 ${clock}`;
  if (day === toLocalDateStr(shiftDays(now, -1))) return `昨日 ${clock}`;
  if (d.getFullYear() === now.getFullYear()) {
    return `${d.getMonth() + 1}月${d.getDate()}日 ${clock}`;
  }
  return `${day} ${clock}`;
}
