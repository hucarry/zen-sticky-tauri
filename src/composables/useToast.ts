import { ref } from 'vue';
import type { ToastItem } from '../components/ToastContainer.vue';

export function useToast() {
  const toasts = ref<ToastItem[]>([]);
  let toastSeq = 0;
  const toastTimers = new Map<string, ReturnType<typeof setTimeout>>();

  function dismissToast(id: string) {
    const timer = toastTimers.get(id);
    if (timer) {
      clearTimeout(timer);
      toastTimers.delete(id);
    }
    toasts.value = toasts.value.filter(t => t.id !== id);
  }

  function showToast(message: string, onUndo?: () => void) {
    // 单调递增的 id 取代 Math.random()：不必再依赖「大概不会撞」。
    const id = `toast-${++toastSeq}`;

    // 撤销必须只生效一次。此前点了撤销 toast 不消失，可以反复点、反复调 api.undo()，
    // 一路回滚到更早的状态。
    const once = onUndo
      ? () => {
          dismissToast(id);
          onUndo();
        }
      : undefined;

    toasts.value.push({ id, message, onUndo: once });
    toastTimers.set(
      id,
      setTimeout(() => dismissToast(id), 4000)
    );
  }

  function cleanupToasts() {
    for (const timer of toastTimers.values()) clearTimeout(timer);
    toastTimers.clear();
  }

  return {
    toasts,
    showToast,
    dismissToast,
    cleanupToasts,
  };
}
