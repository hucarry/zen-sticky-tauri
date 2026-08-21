<template>
  <div class="drawer-overlay" @click.self="$emit('close')">
    <div class="drawer-card">
      <!-- 顶部收起短横线 -->
      <div class="drawer-handle" @click="$emit('close')"></div>

      <div class="drawer-header">
        <span class="drawer-title">设置截止时间</span>
        <button class="drawer-close-btn" @click="$emit('close')">&times;</button>
      </div>

      <!-- 快速预设 -->
      <div class="presets-wrap">
        <button
          v-for="p in presets"
          :key="p.label"
          class="preset-pill"
          @click="$emit('select-preset', p.due)"
        >
          {{ p.label }}
        </button>
      </div>

      <!-- 月历切换 -->
      <div class="cal-nav-bar">
        <button class="arrow-btn" @click="changeMonth(-1)">
          <ChevronLeft :size="12" />
        </button>
        <span class="month-title">{{ year }}年 {{ month }}月</span>
        <button class="arrow-btn" @click="changeMonth(1)">
          <ChevronRight :size="12" />
        </button>
      </div>

      <!-- 星期 -->
      <div class="weekdays-grid">
        <span v-for="w in ['一', '二', '三', '四', '五', '六', '日']" :key="w">{{ w }}</span>
      </div>

      <!-- 42格网格 -->
      <div class="days-grid">
        <div
          v-for="cell in monthGrid"
          :key="cell.date"
          class="day-box"
          :class="{
            'out-month': !cell.in_month,
            'is-today': cell.is_today,
            'is-selected': selectedDateStr === cell.date,
          }"
          @click="selectDate(cell)"
        >
          {{ cell.day }}
        </div>
      </div>

      <!-- 时刻选择 -->
      <div class="time-row">
        <span>提醒时刻:</span>
        <select v-model="selectedTime" class="time-dropdown">
          <option value="09:00">09:00 上午</option>
          <option value="12:00">12:00 中午</option>
          <option value="14:30">14:30 下午</option>
          <option value="18:00">18:00 傍晚</option>
          <option value="21:00">21:00 晚间</option>
          <option value="23:59">23:59 全天结束</option>
        </select>
      </div>

      <!-- 底部动作 -->
      <div class="drawer-actions">
        <button class="btn-clear" @click="$emit('clear-due')">清除时间</button>
        <button class="btn-confirm" @click="confirmCustomDue">确定</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, watch } from 'vue';
import { ChevronLeft, ChevronRight } from 'lucide-vue-next';
import { api } from '../api/tauri';
import type { Preset, DayCell } from '../types';
import { toLocalDateStr } from '../lib/localdate';

const props = defineProps<{
  initialDue: string | null;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'select-preset', due: string | null): void;
  (e: 'confirm-due', dueIso: string): void;
  (e: 'clear-due'): void;
}>();

const presets = ref<Preset[]>([]);
const monthGrid = ref<DayCell[]>([]);

const today = new Date();
const year = ref(today.getFullYear());
const month = ref(today.getMonth() + 1);
const selectedDateStr = ref<string>(
  props.initialDue ? props.initialDue.slice(0, 10) : toLocalDateStr(today)
);
const selectedTime = ref('18:00');

async function loadMonthGrid() {
  monthGrid.value = await api.getMonthGrid(year.value, month.value);
}

function changeMonth(delta: number) {
  let m = month.value + delta;
  let y = year.value;
  if (m > 12) {
    m = 1;
    y += 1;
  } else if (m < 1) {
    m = 12;
    y -= 1;
  }
  year.value = y;
  month.value = m;
  loadMonthGrid();
}

function selectDate(cell: DayCell) {
  selectedDateStr.value = cell.date;
}

function confirmCustomDue() {
  const iso = `${selectedDateStr.value}T${selectedTime.value}`;
  emit('confirm-due', iso);
}

onMounted(async () => {
  presets.value = await api.getPickerPresets();
  await loadMonthGrid();
});

watch(
  () => props.initialDue,
  (val) => {
    if (val) {
      selectedDateStr.value = val.slice(0, 10);
      const timePart = val.slice(11, 16);
      if (timePart) selectedTime.value = timePart;
    }
  }
);
</script>

<style scoped>
.drawer-overlay {
  position: absolute;
  inset: 0;
  background: rgba(0, 0, 0, 0.3);
  backdrop-filter: blur(2px);
  z-index: 50;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  border-radius: var(--radius-card);
  overflow: hidden;
}

.drawer-card {
  background: #ffffff;
  border-top: 1px solid rgba(0, 0, 0, 0.08);
  border-top-left-radius: 14px;
  border-top-right-radius: 14px;
  padding: 8px 12px 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  box-shadow: 0 -4px 20px rgba(0, 0, 0, 0.15);
  animation: slide-up 0.22s cubic-bezier(0.16, 1, 0.3, 1);
}

.drawer-handle {
  width: 28px;
  height: 3px;
  border-radius: 9999px;
  background: #cbd5e1;
  margin: 0 auto;
  cursor: pointer;
}

.drawer-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.drawer-title {
  font-size: 11px;
  font-weight: 700;
  color: #1e293b;
}

.drawer-close-btn {
  border: none;
  background: transparent;
  font-size: 14px;
  color: #94a3b8;
  cursor: pointer;
  line-height: 1;
}

.presets-wrap {
  display: flex;
  flex-wrap: wrap;
  gap: 3px;
}

.preset-pill {
  font-size: 9px;
  padding: 2px 6px;
  border-radius: 9999px;
  border: 1px solid rgba(0, 0, 0, 0.08);
  background: #f8fafc;
  color: #475569;
  cursor: pointer;
  transition: all 0.1s ease;
}

.preset-pill:hover {
  background: #ede9fe;
  border-color: #a78bfa;
  color: #7c3aed;
}

.cal-nav-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.month-title {
  font-size: 10.5px;
  font-weight: 600;
  color: #1e293b;
}

.arrow-btn {
  border: none;
  background: transparent;
  color: #64748b;
  cursor: pointer;
  display: flex;
  align-items: center;
}

.weekdays-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  text-align: center;
  font-size: 8.5px;
  color: #94a3b8;
  font-weight: 600;
}

.days-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 1.5px;
}

.day-box {
  height: 20px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 9.5px;
  border-radius: 3px;
  cursor: pointer;
  color: #1e293b;
}

.day-box:hover {
  background: #ede9fe;
}

.day-box.out-month {
  opacity: 0.3;
}

.day-box.is-today {
  border: 1px solid #8b5cf6;
  font-weight: 700;
}

.day-box.is-selected {
  background: #8b5cf6;
  color: #ffffff;
  font-weight: 700;
}

.time-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 10px;
  color: #64748b;
}

.time-dropdown {
  border: 1px solid #cbd5e1;
  border-radius: 4px;
  padding: 1px 4px;
  font-size: 10px;
  background: #f8fafc;
  outline: none;
}

.drawer-actions {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-top: 2px;
}

.btn-clear {
  border: none;
  background: transparent;
  color: #94a3b8;
  font-size: 10px;
  cursor: pointer;
}

.btn-clear:hover {
  color: #f43f5e;
}

.btn-confirm {
  padding: 3px 12px;
  border-radius: 4px;
  border: none;
  background: #8b5cf6;
  color: #ffffff;
  font-size: 10.5px;
  font-weight: 600;
  cursor: pointer;
}

@keyframes slide-up {
  from {
    transform: translateY(100%);
  }
  to {
    transform: translateY(0);
  }
}
</style>
