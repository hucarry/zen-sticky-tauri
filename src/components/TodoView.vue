<template>
  <div class="todo-view-container zen-scroll">
    <!-- 顶部快速新增输入框 -->
    <div class="todo-input-wrapper">
      <span class="input-plus-icon">+</span>
      <input
        v-model="inputVal"
        type="text"
        placeholder="输入新待办并回车..."
        class="todo-input-field"
        @keydown.enter="handleAdd"
      />
    </div>

    <!-- 未完成待办列表 -->
    <div class="todo-items-list">
      <div
        v-for="item in activeItems"
        :key="item.id"
        class="todo-card-row"
        :class="{
          'is-pinned': item.is_pinned,
          'is-dragging': draggingId === item.id,
          'is-drag-over': dragOverId === item.id && draggingId !== item.id,
        }"
        draggable="true"
        @dragstart="handleDragStart(item.id, $event)"
        @dragover.prevent="handleDragOver(item.id)"
        @dragleave="handleDragLeave(item.id)"
        @drop.prevent="handleDrop(item.id)"
        @dragend="handleDragEnd"
      >
        <!-- 主待办行 -->
        <div class="todo-main-content">
          <!-- 拖拽手柄 -->
          <span class="drag-handle" title="拖拽排序">
            <GripVertical :size="10" />
          </span>

          <!-- 圆形 Checkbox -->
          <div
            class="circle-check-btn"
            :class="{ 'is-checked': item.completed }"
            @click="$emit('toggle-todo', item.id)"
          >
            <Check v-if="item.completed" :size="9" stroke-width="3" />
          </div>

          <!-- 待办文字与标签区域 -->
          <div class="todo-body-col">
            <!-- 标题文字 -->
            <!--
              renderTodoText 来自 lib/markup.ts：先转义 & < > 再套用行内标记，
              注入载荷有测试覆盖（src/lib/__tests__/markup.test.ts）。
              这里用 disable/enable 成对包裹而非 disable-next-line —— 元素跨多行时，
              规则报的是 v-html 属性所在的行，不是开标签那一行。
            -->
            <!-- eslint-disable vue/no-v-html -->
            <div
              class="todo-text-content"
              contenteditable="true"
              @blur="handleTextBlur(item.id, $event)"
              v-html="renderTodoText(item.text)"
            ></div>
            <!-- eslint-enable vue/no-v-html -->

            <!-- 底部元信息标签栏 -->
            <div class="todo-meta-row">
              <!-- 到期时间标签 -->
              <div
                v-if="item.due_at"
                class="meta-chip due-chip"
                :class="{ 'is-overdue': isOverdue(item.due_at) }"
                title="修改时间"
                @click="$emit('open-time-picker', item.id, item.due_at)"
              >
                <span v-if="isOverdue(item.due_at)" class="overdue-dot">🔴</span>
                <Clock v-else :size="10" />
                <span>{{ formatSmartDue(item.due_at) }}</span>
              </div>

              <!-- 待定时间（无时间时点击添加） -->
              <div
                v-else
                class="meta-chip set-due-chip"
                title="设置截止时间"
                @click="$emit('open-time-picker', item.id, null)"
              >
                <Clock :size="10" />
                <span>设置时间</span>
              </div>

              <!-- 子任务进度徽标 -->
              <div
                v-if="item.subtasks && item.subtasks.length > 0"
                class="meta-chip subtask-progress-badge"
                :class="{ 'all-done': isAllSubtasksDone(item) }"
                title="展开/折叠子任务"
                @click="$emit('toggle-subtasks-collapsed', item.id)"
              >
                <ListTree :size="9" />
                <span>{{ getSubtaskProgress(item) }}</span>
              </div>

              <!-- + 拆解 快捷按钮 -->
              <button
                v-if="!item.subtasks || item.subtasks.length === 0"
                class="btn-dismantle"
                title="拆解为子任务"
                @click="$emit('add-subtask', item.id)"
              >
                + 拆解
              </button>

              <!-- 置顶按钮 -->
              <button
                class="btn-item-action"
                :class="{ active: item.is_pinned }"
                title="置顶"
                @click="$emit('toggle-pin', item.id)"
              >
                <Pin :size="10" />
              </button>

              <!-- 删除按钮 -->
              <button
                class="btn-item-action btn-del"
                title="删除待办"
                @click="$emit('delete-todo', item.id)"
              >
                <X :size="11" />
              </button>
            </div>
          </div>
        </div>

        <!-- 子任务折叠区 -->
        <div
          v-if="item.subtasks && item.subtasks.length > 0 && !item.subtasks_collapsed"
          class="subtask-list-container"
        >
          <div
            v-for="st in item.subtasks"
            :key="st.id"
            class="subtask-row"
            :class="{ 'is-completed': st.completed }"
          >
            <!-- 圆形子任务复选框 -->
            <div
              class="subtask-circle-check"
              :class="{ 'is-checked': st.completed }"
              @click="$emit('toggle-subtask', item.id, st.id)"
            >
              <Check v-if="st.completed" :size="7" stroke-width="3" />
            </div>

            <!-- 子任务文本 -->
            <!-- eslint-disable vue/no-v-html -->
            <span
              class="subtask-text-span"
              contenteditable="true"
              @blur="handleSubtaskTextBlur(item.id, st.id, $event)"
              v-html="renderTodoText(st.text)"
            ></span>
            <!-- eslint-enable vue/no-v-html -->

            <!-- 删除子任务 -->
            <button
              class="subtask-del-btn"
              title="删除子任务"
              @click="$emit('delete-subtask', item.id, st.id)"
            >
              <X :size="9" />
            </button>
          </div>

          <!-- 添加子任务按钮 -->
          <button class="btn-add-subtask-quick" @click="$emit('add-subtask', item.id)">
            + 添加子任务
          </button>
        </div>
      </div>
    </div>

    <!-- 已完成待办手风琴折叠区 -->
    <div v-if="completedItems.length > 0" class="completed-accordion">
      <div class="completed-header" @click="$emit('toggle-completed-collapsed')">
        <div class="completed-title-row">
          <ChevronDown
            class="chevron-arrow"
            :class="{ 'arrow-collapsed': isCompletedCollapsed }"
            :size="12"
          />
          <span class="completed-label">已完成 ({{ completedItems.length }})</span>
        </div>
        <button class="btn-clear-completed" @click.stop="$emit('clear-completed')">清空</button>
      </div>

      <div v-if="!isCompletedCollapsed" class="completed-items-list">
        <div v-for="item in completedItems" :key="item.id" class="todo-card-row completed">
          <div class="todo-main-content">
            <!-- 勾选完成状态 -->
            <div class="circle-check-btn is-checked" @click="$emit('toggle-todo', item.id)">
              <Check :size="9" stroke-width="3" />
            </div>

            <div class="todo-body-col">
              <!-- eslint-disable-next-line vue/no-v-html -->
              <div class="todo-text-content" v-html="renderTodoText(item.text)"></div>
              <div v-if="item.due_at" class="todo-meta-row">
                <div
                  class="meta-chip completed-due-chip"
                  :class="{ 'is-overdue': isOverdue(item.due_at) }"
                >
                  <span v-if="isOverdue(item.due_at)">🔴</span>
                  <span>{{ formatSmartDue(item.due_at) }}</span>
                </div>
              </div>
            </div>

            <button
              class="btn-item-action btn-del"
              title="删除"
              @click="$emit('delete-todo', item.id)"
            >
              <X :size="11" />
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue';
import { Check, Clock, ListTree, Pin, X, ChevronDown, GripVertical } from 'lucide-vue-next';
import type { TodoItem } from '../types';
import { renderTodoText, domToMarkdown } from '../lib/markup';
import { formatSmartDue } from '../lib/localdate';

const props = defineProps<{
  todoItems: TodoItem[];
  isCompletedCollapsed: boolean;
}>();

const emit = defineEmits<{
  (e: 'add-todo', text: string): void;
  (e: 'toggle-todo', id: string): void;
  (e: 'delete-todo', id: string): void;
  (e: 'update-text', id: string, text: string): void;
  (e: 'toggle-pin', id: string): void;
  (e: 'open-time-picker', id: string, due: string | null): void;
  (e: 'add-subtask', id: string): void;
  (e: 'toggle-subtask', id: string, subtaskId: string): void;
  (e: 'delete-subtask', id: string, subtaskId: string): void;
  (e: 'update-subtask-text', id: string, subtaskId: string, text: string): void;
  (e: 'toggle-subtasks-collapsed', id: string): void;
  (e: 'toggle-completed-collapsed'): void;
  (e: 'clear-completed'): void;
  (e: 'reorder-todo', fromId: string, toId: string): void;
}>();

const inputVal = ref('');
const draggingId = ref<string | null>(null);
const dragOverId = ref<string | null>(null);

function handleDragStart(id: string, event: DragEvent) {
  const target = event.target as HTMLElement | null;
  if (target?.closest('[contenteditable="true"], button, input')) {
    event.preventDefault();
    return;
  }
  draggingId.value = id;
  if (event.dataTransfer) {
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', id);
  }
}

function handleDragOver(id: string) {
  if (draggingId.value && draggingId.value !== id) {
    dragOverId.value = id;
  }
}

function handleDragLeave(id: string) {
  if (dragOverId.value === id) {
    dragOverId.value = null;
  }
}

function handleDrop(targetId: string) {
  const fromId = draggingId.value;
  draggingId.value = null;
  dragOverId.value = null;
  if (fromId && fromId !== targetId) {
    emit('reorder-todo', fromId, targetId);
  }
}

function handleDragEnd() {
  draggingId.value = null;
  dragOverId.value = null;
}

const activeItems = computed(() => (props.todoItems || []).filter(i => !i.completed));
const completedItems = computed(() => (props.todoItems || []).filter(i => i.completed));

function handleAdd() {
  const text = inputVal.value.trim();
  if (text) {
    emit('add-todo', text);
    inputVal.value = '';
  }
}

function handleTextBlur(id: string, event: FocusEvent) {
  const target = event.target as HTMLElement;
  const newText = domToMarkdown(target);
  emit('update-text', id, newText);
}

function handleSubtaskTextBlur(id: string, subtaskId: string, event: FocusEvent) {
  const target = event.target as HTMLElement;
  const newText = domToMarkdown(target);
  emit('update-subtask-text', id, subtaskId, newText);
}

function isOverdue(due: string | null): boolean {
  if (!due) return false;
  return new Date(due) < new Date();
}

function getSubtaskProgress(item: TodoItem): string {
  const done = (item.subtasks || []).filter(s => s.completed).length;
  const total = (item.subtasks || []).length;
  return `${done}/${total}`;
}

function isAllSubtasksDone(item: TodoItem): boolean {
  if (!item.subtasks || item.subtasks.length === 0) return false;
  return item.subtasks.every(s => s.completed);
}
</script>

<style scoped>
.todo-view-container {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  padding: 8px 10px;
  gap: 8px;
}

/* 顶部快速输入框 */
.todo-input-wrapper {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(0, 0, 0, 0.025);
  border: 1px solid rgba(0, 0, 0, 0.06);
  border-radius: 6px;
  padding: 4px 8px;
  transition: all 0.15s ease;
}

.todo-input-wrapper:focus-within {
  background: #ffffff;
  border-color: rgba(139, 92, 246, 0.5);
  box-shadow: 0 0 0 2px rgba(139, 92, 246, 0.1);
}

.input-plus-icon {
  font-size: 13px;
  font-weight: 700;
  color: var(--text-light);
}

.todo-input-field {
  flex: 1;
  border: none;
  background: transparent;
  outline: none;
  font-size: 11px;
  color: var(--text-main);
  font-family: inherit;
}

.todo-input-field::placeholder {
  color: var(--text-light);
}

/* 待办列表 */
.todo-items-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.todo-card-row {
  display: flex;
  flex-direction: column;
  background: transparent;
  border-bottom: 1px solid rgba(0, 0, 0, 0.03);
  padding-bottom: 6px;
  transition: all 0.12s ease;
}

.todo-card-row.is-pinned {
  border-left: 2px solid #8b5cf6;
  padding-left: 4px;
}

.todo-card-row.is-dragging {
  opacity: 0.45;
}

.todo-card-row.is-drag-over {
  border-top: 2px solid var(--tab-accent, #8b5cf6);
  padding-top: 4px;
}

.todo-main-content {
  display: flex;
  align-items: flex-start;
  gap: 6px;
}

.drag-handle {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 10px;
  height: 16px;
  margin-left: -4px;
  color: var(--text-light);
  opacity: 0;
  cursor: grab;
  flex-shrink: 0;
  transition: opacity 0.15s ease;
}

.todo-card-row:hover .drag-handle {
  opacity: 0.65;
}

.drag-handle:hover {
  opacity: 1 !important;
}

.drag-handle:active {
  cursor: grabbing;
}

/* 圆形 Checkbox */
.circle-check-btn {
  width: 15px;
  height: 15px;
  min-width: 15px;
  border-radius: 50%;
  border: 1.5px solid #94a3b8;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  margin-top: 1px;
  background: #ffffff;
  transition: all 0.12s ease;
}

.circle-check-btn:hover {
  border-color: #8b5cf6;
  transform: scale(1.08);
}

.circle-check-btn.is-checked {
  background: #8b5cf6;
  border-color: #8b5cf6;
  color: #ffffff;
}

.todo-body-col {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.todo-text-content {
  font-size: 11.5px;
  line-height: 1.4;
  color: var(--text-main);
  word-break: break-word;
  outline: none;
  user-select: text;
  -webkit-user-select: text;
}

.todo-card-row.completed .todo-text-content {
  text-decoration: line-through;
  opacity: 0.6;
}

/* 底部标签栏 */
.todo-meta-row {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
  margin-top: 2px;
}

.meta-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 9px;
  font-family: var(--font-mono);
  padding: 1px 5px;
  border-radius: 4px;
  line-height: 1.2;
  cursor: pointer;
  transition: all 0.12s ease;
}

.due-chip {
  background: rgba(0, 0, 0, 0.04);
  color: var(--text-muted);
}

.due-chip.is-overdue {
  background: #fee2e2;
  color: #e11d48;
  font-weight: 600;
}

.set-due-chip {
  background: transparent;
  color: var(--text-light);
  border: 1px dashed rgba(0, 0, 0, 0.1);
}

.set-due-chip:hover {
  background: rgba(0, 0, 0, 0.04);
  color: var(--text-muted);
}

.subtask-progress-badge {
  background: rgba(139, 92, 246, 0.1);
  color: #7c3aed;
  font-weight: 600;
}

.subtask-progress-badge.all-done {
  background: rgba(16, 185, 129, 0.12);
  color: #047857;
}

.btn-dismantle {
  border: none;
  background: transparent;
  color: #8b5cf6;
  font-size: 9px;
  font-weight: 600;
  cursor: pointer;
  padding: 1px 3px;
  border-radius: 3px;
}

.btn-dismantle:hover {
  background: rgba(139, 92, 246, 0.1);
}

.btn-item-action {
  border: none;
  background: transparent;
  color: var(--text-light);
  cursor: pointer;
  padding: 1px;
  border-radius: 3px;
  display: flex;
  align-items: center;
  justify-content: center;
  opacity: 0.4;
  transition: all 0.12s ease;
}

.todo-card-row:hover .btn-item-action {
  opacity: 1;
}

.btn-item-action:hover {
  color: var(--text-main);
  background: rgba(0, 0, 0, 0.05);
}

.btn-item-action.btn-del:hover {
  color: #f43f5e;
}

/* 子任务 */
.subtask-list-container {
  margin-left: 17px;
  padding-left: 8px;
  border-left: 1.5px solid rgba(148, 163, 184, 0.35);
  margin-top: 4px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.subtask-row {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 10.5px;
}

.subtask-circle-check {
  width: 11px;
  height: 11px;
  min-width: 11px;
  border-radius: 50%;
  border: 1px solid #94a3b8;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  background: #ffffff;
  transition: all 0.1s ease;
}

.subtask-circle-check.is-checked {
  background: #8b5cf6;
  border-color: #8b5cf6;
  color: #ffffff;
}

.subtask-text-span {
  flex: 1;
  color: var(--text-main);
  outline: none;
  user-select: text;
  -webkit-user-select: text;
}

.subtask-row.is-completed .subtask-text-span {
  text-decoration: line-through;
  opacity: 0.6;
}

.subtask-del-btn {
  border: none;
  background: transparent;
  color: var(--text-light);
  cursor: pointer;
  opacity: 0;
}

.subtask-row:hover .subtask-del-btn {
  opacity: 0.8;
}

.btn-add-subtask-quick {
  align-self: flex-start;
  border: none;
  background: transparent;
  color: #94a3b8;
  font-size: 9px;
  cursor: pointer;
  padding: 1px 3px;
  border-radius: 3px;
}

.btn-add-subtask-quick:hover {
  color: #7c3aed;
  background: rgba(139, 92, 246, 0.08);
}

/* 已完成区域 */
.completed-accordion {
  margin-top: 8px;
  border-top: 1px solid rgba(0, 0, 0, 0.06);
  padding-top: 6px;
}

.completed-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  cursor: pointer;
  padding: 2px 0;
}

.completed-title-row {
  display: flex;
  align-items: center;
  gap: 4px;
}

.chevron-arrow {
  color: var(--text-muted);
  transition: transform 0.18s ease;
}

.chevron-arrow.arrow-collapsed {
  transform: rotate(-90deg);
}

.completed-label {
  font-size: 10.5px;
  font-weight: 700;
  color: var(--text-muted);
}

.btn-clear-completed {
  border: none;
  background: transparent;
  color: #e11d48;
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
  padding: 1px 4px;
}

.btn-clear-completed:hover {
  text-decoration: underline;
}

.completed-items-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 4px;
}

.completed-due-chip {
  background: rgba(0, 0, 0, 0.04);
  color: var(--text-light);
}

.completed-due-chip.is-overdue {
  background: #fee2e2;
  color: #e11d48;
}
</style>
