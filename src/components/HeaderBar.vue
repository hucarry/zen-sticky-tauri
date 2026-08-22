<template>
  <header class="note-header" data-tauri-drag-region @mousedown="handleMouseDown">
    <div class="header-left" data-tauri-drag-region>
      <span class="note-title" data-tauri-drag-region>{{ title }}</span>
      <span
        class="category-type-pill"
        :class="{
          'pill-secret': catType === 'secret',
          'pill-todo': catType === 'todo',
          'pill-timeline': catType === 'timeline',
          'pill-normal': catType === 'normal',
        }"
        data-tauri-drag-region
      >
        {{ badgeText }}
      </span>
    </div>

    <div class="header-actions" @mousedown.stop>
      <!-- 锁屏按钮 (仅私密分类显示) -->
      <button
        v-if="catType === 'secret'"
        class="header-action-btn btn-rose"
        title="立即锁定私密便签"
        @click.stop="$emit('lock-secret')"
      >
        <Lock :size="11" />
      </button>

      <!-- 菜单 -->
      <button
        class="header-action-btn"
        title="菜单 (Ctrl+M)"
        @click.stop="$emit('toggle-more-menu')"
      >
        <MoreHorizontal :size="12" />
      </button>

      <!-- 切换主题 -->
      <button class="header-action-btn" title="切换主题" @click.stop="$emit('next-theme')">
        <Contrast :size="11" />
      </button>

      <!-- 置顶 -->
      <button
        class="header-action-btn"
        :class="{ 'is-active': isPinned }"
        :title="isPinned ? '取消固定置顶' : '固定置顶'"
        @click.stop="$emit('toggle-pin')"
      >
        <Pin :size="11" :class="{ 'pin-rotated': !isPinned }" />
      </button>

      <!-- 最小化 -->
      <button class="header-action-btn" title="最小化" @click.stop="$emit('minimize')">
        <Minus :size="11" />
      </button>

      <!-- 关闭 -->
      <button class="header-action-btn btn-danger" title="关闭" @click.stop="$emit('close')">
        <X :size="11" />
      </button>
    </div>
  </header>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { MoreHorizontal, Contrast, Pin, Minus, X, Lock } from 'lucide-vue-next';
import { api } from '../api/tauri';
import type { CategoryType } from '../types';

const props = defineProps<{
  title: string;
  catType: CategoryType;
  isPinned: boolean;
}>();

defineEmits<{
  (e: 'toggle-more-menu'): void;
  (e: 'next-theme'): void;
  (e: 'toggle-pin'): void;
  (e: 'minimize'): void;
  (e: 'close'): void;
  (e: 'lock-secret'): void;
}>();

function handleMouseDown(e: MouseEvent) {
  if (
    e.buttons === 1 &&
    !(e.target as HTMLElement).closest('button, input, select, textarea, [contenteditable]')
  ) {
    api.startDragging();
  }
}

const badgeText = computed(() => {
  switch (props.catType) {
    case 'todo':
      return '待办';
    case 'timeline':
      return '时间线';
    case 'normal':
      return '记事';
    case 'secret':
      return '🔒 私密';
    default:
      return '便签';
  }
});
</script>

<style scoped>
.note-header {
  height: 32px;
  min-height: 32px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px;
  border-bottom: 1px solid rgba(0, 0, 0, 0.05);
  background: transparent;
  cursor: move;
  flex-shrink: 0;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 5px;
  overflow: hidden;
  flex-shrink: 0;
}

.note-title {
  font-weight: 700;
  font-size: 11.5px;
  color: var(--text-main);
  letter-spacing: -0.2px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 110px;
}

.category-type-pill {
  font-size: 8.5px;
  font-weight: 600;
  padding: 1px 5px;
  border-radius: 4px;
  background: rgba(0, 0, 0, 0.05);
  color: var(--text-muted);
  white-space: nowrap;
  line-height: 1.2;
}

.category-type-pill.pill-todo {
  background: rgba(139, 92, 246, 0.12);
  color: #7c3aed;
}

.category-type-pill.pill-secret {
  background: rgba(244, 63, 94, 0.12);
  color: #e11d48;
}

.category-type-pill.pill-timeline {
  background: rgba(59, 130, 246, 0.12);
  color: #2563eb;
}

.category-type-pill.pill-normal {
  background: rgba(245, 158, 11, 0.12);
  color: #d97706;
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}

.header-action-btn {
  width: 20px;
  height: 20px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  background: transparent;
  color: var(--text-muted);
  border-radius: 4px;
  cursor: pointer;
  transition: all 0.12s ease;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}

.header-action-btn:hover {
  background: rgba(0, 0, 0, 0.06);
  color: var(--text-main);
}

.header-action-btn.is-active {
  background: rgba(139, 92, 246, 0.15);
  color: #7c3aed;
}

.pin-rotated {
  transform: rotate(-45deg);
}

.header-action-btn.btn-danger:hover {
  background: rgba(244, 63, 94, 0.15);
  color: #f43f5e;
}

.header-action-btn.btn-rose {
  color: #f43f5e;
}
</style>
