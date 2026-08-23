<template>
  <div class="timeline-view-container zen-scroll">
    <!-- 周期筛选药丸栏 -->
    <div class="period-pills-bar">
      <div class="period-pills-group">
        <button
          v-for="p in periods"
          :key="p.key"
          class="period-pill-btn"
          :class="{ active: currentPeriod === p.key }"
          @click="$emit('update-period', p.key)"
        >
          {{ p.label }}
        </button>
      </div>

      <button class="btn-add-timeline-item" title="新建日程" @click="isAdding = !isAdding">
        <Plus :size="12" />
      </button>
    </div>

    <!--
      来源分类筛选。后端 timeline_scope 与 get_timeline_groups 早就实现了，但一直
      没有任何界面入口 —— 用户没有办法把时间轴收窄到单个待办清单。
      只有一个待办分类时「全部」和它本身等价，不必占一行。
    -->
    <div v-if="categories.length > 1" class="scope-pills-bar">
      <button
        class="scope-pill-btn"
        :class="{ active: activeScope === 'all' }"
        @click="$emit('update-scope', 'all')"
      >
        全部分类
      </button>
      <button
        v-for="cat in categories"
        :key="cat.id"
        class="scope-pill-btn"
        :class="{ active: activeScope === cat.id }"
        :title="cat.name"
        @click="$emit('update-scope', cat.id)"
      >
        {{ cat.name }}
      </button>
    </div>

    <!-- 快速新增日程面板 -->
    <div v-if="isAdding" class="timeline-quick-add-box">
      <input
        v-model="newText"
        type="text"
        placeholder="输入日程内容..."
        class="timeline-input"
        @keydown.enter="submitAdd"
      />
      <div class="preset-chips-row">
        <button
          v-for="preset in presets"
          :key="preset.label"
          class="preset-mini-pill"
          @click="selectPreset(preset)"
        >
          {{ preset.label }}
        </button>
      </div>
    </div>

    <!-- 时间轴分桶：分组与文案均由后端算好，前端只渲染 -->
    <div class="timeline-buckets-area">
      <div v-for="group in groups" :key="group.id" class="bucket-section">
        <div class="bucket-title-sticky">
          <span>{{ group.title }}</span>
          <span class="bucket-count-badge">{{ group.rows.length }}</span>
        </div>

        <div class="bucket-items-list">
          <div
            v-for="row in group.rows"
            :key="row.id"
            class="timeline-node-row"
            :class="{ completed: row.completed }"
          >
            <!-- 时间节点圆圈 -->
            <div
              class="timeline-node-dot"
              :class="{ 'is-done': row.completed }"
              role="checkbox"
              :aria-checked="row.completed"
              tabindex="0"
              :aria-label="`标记「${row.text}」为${row.completed ? '未完成' : '已完成'}`"
              @click="$emit('toggle-todo', row.id)"
              @keydown.enter.prevent="$emit('toggle-todo', row.id)"
              @keydown.space.prevent="$emit('toggle-todo', row.id)"
            >
              <Check v-if="row.completed" :size="7" stroke-width="3" aria-hidden="true" />
            </div>

            <!-- 内容与时间 -->
            <div class="timeline-node-body">
              <!-- eslint-disable-next-line vue/no-v-html -->
              <div class="timeline-item-title" v-html="renderTodoText(row.text)"></div>
              <div class="timeline-meta-line">
                <button
                  v-if="row.cat_name"
                  class="cat-tag clickable"
                  title="点击切换所属待办分类"
                  @click.stop="openCategoryPicker(row, $event)"
                >
                  {{ row.cat_name }}
                  <span class="cat-tag-arrow">▾</span>
                </button>
                <button
                  class="due-tag"
                  :class="{ 'is-overdue': row.is_overdue }"
                  @click="$emit('open-time-picker', row.id, row.due_at)"
                >
                  {{ row.due_label }}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <p v-if="groups.length === 0" class="timeline-empty">当前筛选下没有日程</p>
    </div>

    <!-- 切换分类浮层弹窗 -->
    <div
      v-if="activeRowForCatPicker"
      class="cat-picker-overlay"
      @click="activeRowForCatPicker = null"
    >
      <div
        class="cat-picker-popover"
        :style="{ top: `${catPickerPos.top}px`, left: `${catPickerPos.left}px` }"
        @click.stop
      >
        <div class="cat-picker-header">移动到待办分类</div>
        <div class="cat-picker-list">
          <button
            v-for="cat in categories"
            :key="cat.id"
            class="cat-picker-item"
            :class="{ active: cat.id === activeRowForCatPicker.cat_id }"
            @click="selectCategory(cat)"
          >
            <span class="cat-picker-name">{{ cat.name }}</span>
            <Check v-if="cat.id === activeRowForCatPicker.cat_id" :size="11" class="check-icon" />
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { Plus, Check } from 'lucide-vue-next';
import type { Category, Preset, TimelineGroup, TimelineRow } from '../types';
import { renderTodoText } from '../lib/markup';

const props = defineProps<{
  groups: TimelineGroup[];
  currentPeriod: string;
  currentScope: string;
  presets: Preset[];
  categories: Category[];
}>();

const emit = defineEmits<{
  (e: 'update-period', period: string): void;
  (e: 'update-scope', scope: string): void;
  (e: 'toggle-todo', id: string): void;
  (e: 'open-time-picker', id: string, due: string | null): void;
  (e: 'add-timeline-item', text: string, due: string | null): void;
  (e: 'move-todo-to-category', todoId: string, targetCatId: string, catName: string): void;
}>();

// 后端在解析不到对应分类时会退回「全部」（见 actions.rs 的 timeline_entries），
// 这里跟着它走，否则删掉被选中的分类之后一个高亮都不剩，界面和实际生效的范围会对不上。
const activeScope = computed(() => {
  if (props.categories.some(c => c.id === props.currentScope)) return props.currentScope;
  return 'all';
});

const periods = [
  { key: 'all', label: '全部' },
  { key: 'day', label: '今天' },
  { key: 'week', label: '本周' },
  { key: 'month', label: '本月' },
  { key: 'someday', label: '待定' },
];

const isAdding = ref(false);
const newText = ref('');
const activeRowForCatPicker = ref<TimelineRow | null>(null);
const catPickerPos = ref<{ top: number; left: number }>({ top: 0, left: 0 });

function openCategoryPicker(row: TimelineRow, event: MouseEvent) {
  const btn = event.currentTarget as HTMLElement;
  const rect = btn.getBoundingClientRect();
  catPickerPos.value = {
    top: rect.bottom + 4,
    left: Math.max(6, Math.min(rect.left, window.innerWidth - 130)),
  };
  activeRowForCatPicker.value = row;
}

function selectCategory(cat: Category) {
  if (activeRowForCatPicker.value) {
    emit('move-todo-to-category', activeRowForCatPicker.value.id, cat.id, cat.name);
    activeRowForCatPicker.value = null;
  }
}
const selectedDue = ref<string | null>(null);

function selectPreset(preset: Preset) {
  selectedDue.value = preset.due;
  submitAdd();
}

function submitAdd() {
  if (newText.value.trim()) {
    emit('add-timeline-item', newText.value.trim(), selectedDue.value);
    newText.value = '';
    selectedDue.value = null;
    isAdding.value = false;
  }
}
</script>

<style scoped>
.timeline-view-container {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  padding: 8px 10px;
  gap: 8px;
}

.timeline-empty {
  padding: 24px 8px;
  text-align: center;
  font-size: 11.5px;
  color: var(--text-muted);
}

.period-pills-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.period-pills-group {
  display: flex;
  gap: 2px;
  background: rgba(0, 0, 0, 0.04);
  padding: 2px;
  border-radius: 9999px;
}

.period-pill-btn {
  border: none;
  background: transparent;
  font-size: 9.5px;
  font-weight: 600;
  padding: 2px 7px;
  border-radius: 9999px;
  color: var(--text-muted);
  cursor: pointer;
  transition: all 0.12s ease;
}

.period-pill-btn.active {
  background: #3b82f6;
  color: #ffffff;
}

.scope-pills-bar {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  margin-top: 4px;
}

.scope-pill-btn {
  border: 1px solid var(--border-color);
  background: transparent;
  font-size: 9.5px;
  font-weight: 600;
  padding: 1px 7px;
  border-radius: 9999px;
  max-width: 96px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  color: var(--text-muted);
  cursor: pointer;
  transition: all 0.12s ease;
}

.scope-pill-btn:hover {
  color: var(--text-main);
}

.scope-pill-btn.active {
  border-color: transparent;
  background: var(--tab-accent, #3b82f6);
  color: #ffffff;
}

.btn-add-timeline-item {
  width: 20px;
  height: 20px;
  border-radius: 4px;
  border: none;
  background: #3b82f6;
  color: #ffffff;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.timeline-quick-add-box {
  background: rgba(0, 0, 0, 0.025);
  border: 1px solid rgba(0, 0, 0, 0.06);
  border-radius: 6px;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.timeline-input {
  border: 1px solid rgba(0, 0, 0, 0.08);
  border-radius: 4px;
  padding: 3px 6px;
  font-size: 11px;
  outline: none;
  background: #ffffff;
}

.preset-chips-row {
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
}

.preset-mini-pill {
  font-size: 8.5px;
  padding: 1px 5px;
  border-radius: 9999px;
  border: 1px solid rgba(0, 0, 0, 0.08);
  background: #ffffff;
  cursor: pointer;
}

.timeline-buckets-area {
  display: flex;
  flex-direction: column;
  gap: 10px;
  position: relative;
}

.bucket-section {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.bucket-title-sticky {
  font-size: 10px;
  font-weight: 700;
  color: var(--text-muted);
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px 0;
}

.bucket-count-badge {
  font-size: 8px;
  background: rgba(0, 0, 0, 0.06);
  padding: 0 4px;
  border-radius: 9999px;
}

.bucket-items-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-left: 6px;
  border-left: 1.5px solid #bfdbfe;
  margin-left: 5px;
}

.timeline-node-row {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  position: relative;
}

.timeline-node-dot {
  width: 11px;
  height: 11px;
  min-width: 11px;
  border-radius: 50%;
  border: 1.5px solid #3b82f6;
  background: #ffffff;
  margin-left: -12.5px;
  margin-top: 2px;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
}

.timeline-node-dot.is-done {
  background: #10b981;
  border-color: #10b981;
  color: #ffffff;
}

.timeline-node-body {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.timeline-item-title {
  font-size: 11px;
  color: var(--text-main);
}

.timeline-node-row.completed .timeline-item-title {
  text-decoration: line-through;
  opacity: 0.6;
}

.timeline-meta-line {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 8.5px;
}

.cat-tag {
  background: rgba(0, 0, 0, 0.05);
  color: var(--text-muted);
  padding: 0.5px 3px;
  border-radius: 3px;
}

.cat-tag.clickable {
  cursor: pointer;
  border: 1px solid rgba(0, 0, 0, 0.08);
  transition: all 0.12s ease;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font: inherit;
}

.cat-tag.clickable:hover {
  background: rgba(139, 92, 246, 0.15);
  color: #7c3aed;
  border-color: rgba(139, 92, 246, 0.3);
}

.cat-tag-arrow {
  font-size: 7px;
  opacity: 0.6;
}

.cat-picker-overlay {
  position: fixed;
  inset: 0;
  z-index: 100;
  background: transparent;
}

.cat-picker-popover {
  position: fixed;
  background: #ffffff;
  border: 1px solid rgba(0, 0, 0, 0.12);
  border-radius: 8px;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.15);
  min-width: 110px;
  max-width: 160px;
  padding: 4px;
  z-index: 101;
  animation: slide-up 0.12s cubic-bezier(0.16, 1, 0.3, 1);
}

.cat-picker-header {
  font-size: 9px;
  font-weight: 700;
  color: #94a3b8;
  padding: 3px 6px;
  border-bottom: 1px solid rgba(0, 0, 0, 0.04);
  margin-bottom: 2px;
}

.cat-picker-list {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.cat-picker-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 4px 6px;
  font-size: 10px;
  color: #334155;
  border: none;
  background: transparent;
  border-radius: 4px;
  cursor: pointer;
  text-align: left;
  transition: all 0.1s ease;
  width: 100%;
}

.cat-picker-item:hover {
  background: rgba(139, 92, 246, 0.1);
  color: #7c3aed;
}

.cat-picker-item.active {
  font-weight: 700;
  color: #7c3aed;
  background: rgba(139, 92, 246, 0.08);
}

.cat-picker-name {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.check-icon {
  color: #7c3aed;
  flex-shrink: 0;
}

.due-tag {
  /* 改成 <button> 后要清掉浏览器默认外观，否则会带边框与灰底 */
  border: none;
  background: none;
  padding: 0;
  font: inherit;
  color: #2563eb;
  cursor: pointer;
}

.due-tag.is-overdue {
  color: var(--accent-rose);
  font-weight: 600;
}
</style>
