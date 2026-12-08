import { ref, type Ref } from 'vue';
import { api } from '../api/tauri';
import type { DockSide, DockState } from '../types';

export interface DockingOptions {
  isMenuOrModalOpen: () => boolean;
  showToast: (message: string) => void;
}

export function useDocking(options: DockingOptions) {
  const isAutoHideEnabled: Ref<boolean> = ref(
    localStorage.getItem('zen_auto_hide_enabled') !== 'false'
  );
  const dockSide = ref<DockSide>('none');
  const dockState = ref<DockState>('expanded');

  let collapseTimer: ReturnType<typeof setTimeout> | null = null;
  let mouseUpTimer: ReturnType<typeof setTimeout> | null = null;
  let moveDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  let initialDockTimer: ReturnType<typeof setTimeout> | null = null;

  function scheduleCollapse(delay = 400) {
    if (collapseTimer) clearTimeout(collapseTimer);
    collapseTimer = setTimeout(async () => {
      if (dockSide.value !== 'none' && isAutoHideEnabled.value) {
        dockState.value = 'collapsed';
        try {
          await api.setWindowDockState(dockSide.value, 'collapsed');
        } catch (err) {
          console.error('收起贴边窗口失败', err);
        }
      }
    }, delay);
  }

  async function checkDockPosition() {
    if (!isAutoHideEnabled.value) return;
    try {
      const info = await api.getWindowDockInfo();
      if (info && info.is_near_edge) {
        dockSide.value = info.side;
        if (dockSide.value !== 'none') {
          scheduleCollapse(1000);
        }
      } else {
        dockSide.value = 'none';
        dockState.value = 'expanded';
      }
    } catch (err) {
      console.error('Dock check failed:', err);
    }
  }

  function handleFooterDrag(e: MouseEvent) {
    if (e.buttons === 1) {
      if (dockSide.value !== 'none') {
        dockSide.value = 'none';
        dockState.value = 'expanded';
      }
      api.startDragging();
    }
  }

  async function handleContainerMouseEnter() {
    if (collapseTimer) {
      clearTimeout(collapseTimer);
      collapseTimer = null;
    }
    if (dockSide.value !== 'none' && dockState.value === 'collapsed') {
      dockState.value = 'expanded';
      try {
        await api.setWindowDockState(dockSide.value, 'expanded');
      } catch (err) {
        console.error('展开贴边窗口失败', err);
      }
    }
  }

  function handleContainerMouseLeave() {
    if (dockSide.value === 'none' || !isAutoHideEnabled.value) return;

    const activeEl = document.activeElement;
    const isInputFocused =
      activeEl &&
      (activeEl.tagName === 'INPUT' ||
        activeEl.tagName === 'TEXTAREA' ||
        activeEl.getAttribute('contenteditable') === 'true');

    if (!options.isMenuOrModalOpen() && !isInputFocused) {
      scheduleCollapse(400);
    }
  }

  async function handleToggleAutoHide() {
    isAutoHideEnabled.value = !isAutoHideEnabled.value;
    localStorage.setItem('zen_auto_hide_enabled', isAutoHideEnabled.value ? 'true' : 'false');
    if (!isAutoHideEnabled.value) {
      dockSide.value = 'none';
      dockState.value = 'expanded';
      try {
        await api.setWindowDockState('right', 'expanded');
      } catch (err) {
        console.error('取消贴边失败', err);
      }
      options.showToast('已关闭贴边自动隐藏');
    } else {
      options.showToast('已开启贴边自动隐藏');
      checkDockPosition();
    }
  }

  function handleWindowMouseUp() {
    if (mouseUpTimer) clearTimeout(mouseUpTimer);
    mouseUpTimer = setTimeout(checkDockPosition, 300);
  }

  function scheduleMoveDockCheck() {
    if (moveDebounceTimer) clearTimeout(moveDebounceTimer);
    moveDebounceTimer = setTimeout(() => {
      checkDockPosition();
    }, 200);
  }

  function startInitialDockCheck() {
    initialDockTimer = setTimeout(checkDockPosition, 600);
  }

  function cleanupDocking() {
    if (collapseTimer) clearTimeout(collapseTimer);
    if (mouseUpTimer) clearTimeout(mouseUpTimer);
    if (moveDebounceTimer) clearTimeout(moveDebounceTimer);
    if (initialDockTimer) clearTimeout(initialDockTimer);
  }

  return {
    isAutoHideEnabled,
    dockSide,
    dockState,
    handleFooterDrag,
    handleContainerMouseEnter,
    handleContainerMouseLeave,
    handleToggleAutoHide,
    handleWindowMouseUp,
    scheduleMoveDockCheck,
    startInitialDockCheck,
    cleanupDocking,
  };
}
