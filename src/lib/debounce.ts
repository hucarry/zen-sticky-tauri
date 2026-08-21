/**
 * 防抖，带 flush。
 *
 * flush 不是可选的便利方法而是正确性的一部分：备忘正文靠防抖后的 emit 落盘，
 * 若组件在定时器触发前被卸载（切换分类、关闭窗口），最后一段输入就永久丢了。
 * 所以调用方必须在 blur 与 onUnmounted 时 flush。
 */
export interface Debounced<A extends unknown[]> {
  (...args: A): void;
  /** 立刻执行挂起的调用（若有）。 */
  flush(): void;
  /** 丢弃挂起的调用。 */
  cancel(): void;
  /** 是否有尚未执行的调用。 */
  pending(): boolean;
}

export function debounce<A extends unknown[]>(
  fn: (...args: A) => void,
  waitMs: number
): Debounced<A> {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let queued: A | null = null;

  const run = () => {
    timer = null;
    const args = queued;
    queued = null;
    if (args) fn(...args);
  };

  const debounced = ((...args: A) => {
    queued = args;
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(run, waitMs);
  }) as Debounced<A>;

  debounced.flush = () => {
    if (timer !== null) {
      clearTimeout(timer);
      run();
    }
  };

  debounced.cancel = () => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
    queued = null;
  };

  debounced.pending = () => timer !== null;

  return debounced;
}
