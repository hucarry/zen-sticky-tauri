/**
 * 块级 Markdown 前缀（`## ` `- ` `> `）的插入位置计算。
 *
 * 抽成纯函数是为了能测：它此前和行内标记（`**` `~~`）走同一条路径，直接把前缀插在
 * 光标处 —— 在 `abc|def` 中间点「标题」会得到 `abc## def`，既不是标题，又污染了正文。
 * 块级标记只在行首成立，所以位置计算不能和「包裹选区」共用一套逻辑。
 */

export interface BlockPrefixResult {
  /** 替换后的完整文本。 */
  text: string;
  /** 插入前缀后，原选区应落在的新位置。 */
  selectionStart: number;
  selectionEnd: number;
}

/**
 * 给选区覆盖到的每一行行首加上 `prefix`。
 *
 * 选区跨行时逐行加，这样「无序列表」按钮能一次把三行变成三个列表项。已经带有同样
 * 前缀的行原样跳过 —— 否则连点两次会得到 `- - 内容`，那是一个内容为 `- 内容` 的
 * 列表项，用户看到的是多出来的一个短横。
 */
export function applyBlockPrefix(
  value: string,
  start: number,
  end: number,
  prefix: string
): BlockPrefixResult {
  // start 为 0 时不能走 lastIndexOf：fromIndex 传 -1 会被当作 0，首字符恰是换行
  // 时会把行首算到 1。
  const lineStart = start === 0 ? 0 : value.lastIndexOf('\n', start - 1) + 1;
  const nextBreak = value.indexOf('\n', end);
  const lineEnd = nextBreak === -1 ? value.length : nextBreak;

  const lines = value.slice(lineStart, lineEnd).split('\n');
  let added = 0;
  const prefixed = lines.map(line => {
    if (line.startsWith(prefix)) return line;
    added += prefix.length;
    return prefix + line;
  });

  // 选区跟着右移：起点只受本行前缀影响，终点受选区内全部新增前缀影响。
  const firstShift = lines[0].startsWith(prefix) ? 0 : prefix.length;
  return {
    text: value.slice(0, lineStart) + prefixed.join('\n') + value.slice(lineEnd),
    selectionStart: start + firstShift,
    selectionEnd: end + added,
  };
}
