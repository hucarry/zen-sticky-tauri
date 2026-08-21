import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { debounce } from '../debounce';

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('debounce', () => {
  it('等待期内的连续调用只落地最后一次', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('甲');
    d('乙');
    d('丙');
    expect(spy).not.toHaveBeenCalled();

    vi.advanceTimersByTime(400);
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith('丙');
  });

  it('每次调用都重新开始计时', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('甲');
    vi.advanceTimersByTime(300);
    d('乙');
    vi.advanceTimersByTime(300);
    expect(spy).not.toHaveBeenCalled();

    vi.advanceTimersByTime(100);
    expect(spy).toHaveBeenCalledWith('乙');
  });

  it('间隔足够长的调用各自落地', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('甲');
    vi.advanceTimersByTime(400);
    d('乙');
    vi.advanceTimersByTime(400);

    expect(spy).toHaveBeenCalledTimes(2);
  });
});

describe('flush', () => {
  it('立刻执行挂起的调用', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('未保存的最后一段');
    d.flush();

    expect(spy).toHaveBeenCalledWith('未保存的最后一段');
  });

  it('flush 之后定时器不会再触发一次', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('甲');
    d.flush();
    vi.advanceTimersByTime(1000);

    expect(spy).toHaveBeenCalledTimes(1);
  });

  it('没有挂起调用时 flush 是空操作', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d.flush();
    expect(spy).not.toHaveBeenCalled();
  });

  it('这是卸载时不丢数据的唯一保障', () => {
    // 组件在定时器触发前被卸载（切分类、关窗口），若不 flush，
    // 最后一段输入永久丢失。
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('最后一句');
    // 模拟卸载：先 flush 再停掉
    d.flush();
    d.cancel();
    vi.advanceTimersByTime(1000);

    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith('最后一句');
  });
});

describe('cancel', () => {
  it('丢弃挂起的调用', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('甲');
    d.cancel();
    vi.advanceTimersByTime(1000);

    expect(spy).not.toHaveBeenCalled();
  });

  it('cancel 之后仍可继续使用', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    d('甲');
    d.cancel();
    d('乙');
    vi.advanceTimersByTime(400);

    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy).toHaveBeenCalledWith('乙');
  });
});

describe('pending', () => {
  it('反映是否有尚未执行的调用', () => {
    const spy = vi.fn();
    const d = debounce(spy, 400);

    expect(d.pending()).toBe(false);
    d('甲');
    expect(d.pending()).toBe(true);
    vi.advanceTimersByTime(400);
    expect(d.pending()).toBe(false);
  });
});
