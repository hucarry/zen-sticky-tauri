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
              <div class="timeline-item-title">{{ row.text }}</div>
              <div class="timeline-meta-line">
                <span v-if="row.cat_name" class="cat-tag">{{ row.cat_name }}</span>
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
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';
import { Plus, Check } from 'lucide-vue-next';
import type { Preset, TimelineGroup } from '../types';

defineProps<{
  groups: TimelineGroup[];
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
