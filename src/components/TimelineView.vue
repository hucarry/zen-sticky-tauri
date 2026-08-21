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

    <!-- 时间轴分桶 -->
    <div class="timeline-buckets-area">
      <div v-for="b in filteredBuckets" :key="b.id" class="bucket-section">
        <div v-if="b.items.length > 0" class="bucket-title-sticky">
          <span>{{ b.title }}</span>
          <span class="bucket-count-badge">{{ b.items.length }}</span>
        </div>

        <div class="bucket-items-list">
          <div
            v-for="item in b.items"
            :key="item.id"
            class="timeline-node-row"
            :class="{ completed: item.completed }"
          >
            <!-- 时间节点圆圈 -->
            <div
              class="timeline-node-dot"
              :class="{ 'is-done': item.completed }"
              @click="$emit('toggle-todo', item.id)"
            >
              <Check v-if="item.completed" :size="7" stroke-width="3" />
            </div>

            <!-- 内容与时间 -->
            <div class="timeline-node-body">
              <div class="timeline-item-title">{{ item.text }}</div>
              <div class="timeline-meta-line">
                <span v-if="item.categoryName" class="cat-tag">{{ item.categoryName }}</span>
                <span class="due-tag" @click="$emit('open-time-picker', item.id, item.due_at)">
                  {{ formatDue(item.due_at) }}
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue';
import { Plus, Check } from 'lucide-vue-next';
import type { Category, Preset } from '../types';

const props = defineProps<{
  categories: Category[];
  currentPeriod: string;
  presets: Preset[];
}>();

const emit = defineEmits<{
  (e: 'update-period', period: string): void;
  (e: 'toggle-todo', id: string): void;
  (e: 'open-time-picker', id: string, due: string | null): void;
  (e: 'add-timeline-item', text: string, due: string | null): void;
}>();

const periods = [
  { key: 'all', label: '全部' },
  { key: 'day', label: '今天' },
  { key: 'week', label: '本周' },
  { key: 'month', label: '本月' },
  { key: 'someday', label: '待定' },
];

const isAdding = ref(false);
const newText = ref('');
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

interface TimelineItem {
  id: string;
  text: string;
  due_at: string | null;
  completed: boolean;
  categoryName: string;
}

const allItems = computed(() => {
  const list: TimelineItem[] = [];
  props.categories
    .filter(c => c.cat_type === 'todo')
    .forEach(c => {
      (c.todo_items || []).forEach(i => {
        list.push({ ...i, categoryName: c.name });
      });
    });
  return list;
});

const filteredBuckets = computed(() => {
  const now = new Date();
  const overdue: TimelineItem[] = [];
  const today: TimelineItem[] = [];
  const tomorrow: TimelineItem[] = [];
  const thisWeek: TimelineItem[] = [];
  const someday: TimelineItem[] = [];

  allItems.value.forEach(item => {
    if (!item.due_at) {
      if (props.currentPeriod === 'all' || props.currentPeriod === 'someday') {
        someday.push(item);
      }
    } else {
      const d = new Date(item.due_at);
      if (d < now && !item.completed) {
        overdue.push(item);
      } else if (d.toDateString() === now.toDateString()) {
        today.push(item);
      } else {
        const diffDays = Math.ceil((d.getTime() - now.getTime()) / (1000 * 60 * 60 * 24));
        if (diffDays <= 1) {
          tomorrow.push(item);
        } else if (diffDays <= 7) {
          thisWeek.push(item);
        } else {
          today.push(item);
        }
      }
    }
  });

  return [
    { id: 'overdue', title: '⚠️ 已逾期', items: overdue },
    { id: 'today', title: '📌 今日日程', items: today },
    { id: 'tomorrow', title: '📅 明日安排', items: tomorrow },
    { id: 'thisWeek', title: '🗓️ 本周后续', items: thisWeek },
    { id: 'someday', title: '⏳ 待定计划', items: someday },
  ];
});

function formatDue(due: string | null): string {
  if (!due) return '待定';
  const d = new Date(due);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getMonth() + 1}/${d.getDate()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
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

.due-tag {
  color: #2563eb;
  cursor: pointer;
}
</style>
