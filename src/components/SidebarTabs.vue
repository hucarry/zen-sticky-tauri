<template>
  <div class="sidebar-tabs-container">
    <div class="sidebar-tabs-scroll zen-scroll">
      <template v-for="(cat, index) in categories" :key="cat.id">
        <div
          v-if="!cat.is_hidden"
          class="zen-tab"
          :class="{
            'zen-tab-active': index === activeIndex,
            'is-dragging': draggingIdx === index,
            'is-drag-over': dragOverIdx === index && draggingIdx !== index,
          }"
          :style="{ backgroundColor: getTabColor(cat, index) }"
          :title="`${cat.name}（可拖拽排序 / 右键设置）`"
          draggable="true"
          @click="$emit('select-category', index)"
          @contextmenu.prevent="$emit('tab-contextmenu', cat, index)"
          @dragstart="handleDragStart(index, $event)"
          @dragover.prevent="handleDragOver(index)"
          @dragleave="handleDragLeave(index)"
          @drop.prevent="handleDrop(index)"
          @dragend="handleDragEnd"
        >
          <!-- Tab Type Icon -->
          <span class="zen-tab-icon">
            <component :is="getCategoryIcon(cat.cat_type)" :size="12" stroke-width="2.5" />
          </span>

          <!-- Tab Short Text -->
          <span class="zen-tab-text">{{ getShortName(cat.name) }}</span>

          <!-- Count Badge -->
          <span v-if="getCount(cat) > 0" class="zen-tab-badge">
            {{ getCount(cat) }}
          </span>
        </div>
      </template>

      <!-- Add New Tab Button -->
      <button class="zen-tab-add" title="新建便签分类" @click.stop="$emit('open-new-menu')">
        <Plus :size="14" stroke-width="2.5" />
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { CheckSquare, Clock, FileText, Lock, Plus } from 'lucide-vue-next';
import type { Category, CategoryType, PaletteDef } from '../types';

const props = defineProps<{
  categories: Category[];
  activeIndex: number;
  palettes: PaletteDef[];
}>();

const emit = defineEmits<{
  (e: 'select-category', index: number): void;
  (e: 'tab-contextmenu', cat: Category, index: number): void;
  (e: 'open-new-menu'): void;
  (e: 'move-category', index: number, delta: number): void;
}>();

const draggingIdx = ref<number | null>(null);
const dragOverIdx = ref<number | null>(null);

function handleDragStart(index: number, event: DragEvent) {
  draggingIdx.value = index;
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', String(index));
  }
}

function handleDragOver(index: number) {
  if (draggingIdx.value !== null && draggingIdx.value !== index) {
    dragOverIdx.value = index;
  }
}

function handleDragLeave(index: number) {
  if (dragOverIdx.value === index) {
    dragOverIdx.value = null;
  }
}

function handleDrop(targetIndex: number) {
  const from = draggingIdx.value;
  draggingIdx.value = null;
  dragOverIdx.value = null;
  if (from !== null && from !== targetIndex) {
    emit('move-category', from, targetIndex - from);
  }
}

function handleDragEnd() {
  draggingIdx.value = null;
  dragOverIdx.value = null;
}

const DEFAULT_TAB_COLORS = [
  '#8b5cf6', // Lavender / Purple
  '#f59e0b', // Amber / Gold
  '#3b82f6', // Ice Blue
  '#10b981', // Mint Green
  '#f43f5e', // Rose
  '#475569', // Dark Zen
];

function getTabColor(cat: Category, index: number): string {
  if (props.palettes && props.palettes.length > 0) {
    const p = props.palettes[cat.theme_index % props.palettes.length];
    if (p && p.tab_color) return p.tab_color;
  }
  return DEFAULT_TAB_COLORS[index % DEFAULT_TAB_COLORS.length];
}

function getCategoryIcon(catType: CategoryType) {
  switch (catType) {
    case 'todo':
      return CheckSquare;
    case 'timeline':
      return Clock;
    case 'normal':
      return FileText;
    case 'secret':
      return Lock;
    default:
      return FileText;
  }
}

function getShortName(name: string): string {
  const trimmed = name.trim();
  return trimmed.slice(0, 2) || '..';
}

function getCount(cat: Category): number {
  if (cat.cat_type === 'todo') {
    return (cat.todo_items || []).filter(i => !i.completed).length;
  }
  return 0;
}
</script>

<style scoped>
.sidebar-tabs-container {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  margin-right: -4px;
  position: relative;
  z-index: 1;
  width: 58px;
  flex-shrink: 0;
  padding: 16px 0 16px 0;
}

.sidebar-tabs-scroll {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 6px;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 2px 1px 2px 2px;
  width: 100%;
}

.sidebar-tabs-scroll::-webkit-scrollbar {
  display: none;
}

.zen-tab {
  height: 28px;
  min-height: 28px;
  width: 48px;
  border-top-left-radius: 8px;
  border-bottom-left-radius: 8px;
  border-top-right-radius: 0;
  border-bottom-right-radius: 0;
  transition:
    width 0.2s cubic-bezier(0.34, 1.56, 0.64, 1),
    box-shadow 0.2s ease,
    filter 0.18s ease,
    opacity 0.18s ease;
  position: relative;
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 3px;
  cursor: pointer;
  flex-shrink: 0;
  color: #ffffff;
  opacity: 0.9;
  box-shadow: -2px 1px 4px rgba(0, 0, 0, 0.1);
  padding: 0 4px;
  overflow: hidden;
}

.zen-tab:hover:not(.zen-tab-active) {
  width: 54px !important;
  opacity: 1;
  filter: brightness(1.05);
}

.zen-tab.zen-tab-active {
  width: 58px !important;
  opacity: 1 !important;
  box-shadow: -3px 3px 8px rgba(0, 0, 0, 0.16);
}

.zen-tab.is-dragging {
  opacity: 0.45 !important;
}

.zen-tab.is-drag-over {
  outline: 2px solid #ffffff;
  outline-offset: -2px;
  transform: translateY(1px);
}

.zen-tab-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  filter: drop-shadow(0 1px 1px rgba(0, 0, 0, 0.25));
}

.zen-tab-text {
  letter-spacing: 0.02em;
  font-size: 10px;
  font-weight: 700;
  line-height: 1;
  white-space: nowrap;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
  user-select: none;
}

.zen-tab-badge {
  display: flex;
  align-items: center;
  justify-content: center;
  min-width: 14px;
  height: 14px;
  padding: 0 3px;
  border-radius: 9999px;
  background: rgba(255, 255, 255, 0.9);
  color: #1e293b;
  font-size: 8.5px;
  font-weight: 800;
  line-height: 1;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
}

.zen-tab-add {
  height: 28px;
  min-height: 28px;
  width: 44px;
  padding: 0;
  background-color: rgba(241, 245, 249, 0.9);
  color: #64748b;
  border: 1px dashed rgba(148, 163, 184, 0.7);
  border-right: none;
  box-shadow: none;
  opacity: 0.85;
  border-top-left-radius: 8px;
  border-bottom-left-radius: 8px;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s ease;
  flex-shrink: 0;
}

.zen-tab-add:hover {
  width: 50px !important;
  background-color: #ffffff !important;
  color: #1e293b !important;
  border-color: #64748b !important;
  border-style: solid;
  opacity: 1;
}

/* ==========================================================================
   左侧泊靠镜像对称样式 (Dock Left Symmetrical Styles)
   平直边贴紧屏幕左边界，圆角优雅朝向屏幕内部右侧
   ========================================================================== */
:global(#main-container.dock-left .sidebar-tabs-container) {
  align-items: flex-start;
  margin-left: -4px;
  margin-right: 0;
  padding-left: 0;
}

:global(#main-container.dock-left .sidebar-tabs-scroll) {
  align-items: flex-start;
  padding: 2px 2px 2px 0;
}

:global(#main-container.dock-left .zen-tab) {
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
  border-top-right-radius: 8px;
  border-bottom-right-radius: 8px;
  box-shadow: 2px 1px 6px rgba(0, 0, 0, 0.12);
  flex-direction: row-reverse;
  justify-content: space-between;
  padding: 0 8px 0 6px;
}

:global(#main-container.dock-left .zen-tab.zen-tab-active) {
  box-shadow: 3px 3px 10px rgba(0, 0, 0, 0.18);
}

:global(#main-container.dock-left .zen-tab-add) {
  border-top-left-radius: 0;
  border-bottom-left-radius: 0;
  border-top-right-radius: 8px;
  border-bottom-right-radius: 8px;
  border-left: none;
  border-right: 1px dashed rgba(148, 163, 184, 0.7);
  justify-content: center;
}

:global(#main-container.dock-left .zen-tab-add:hover) {
  border-left: none !important;
  border-right: 1px solid #64748b !important;
}
</style>
