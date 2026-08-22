<template>
  <div
    id="main-container"
    :class="{
      'is-docked': dockSide !== 'none',
      'is-collapsed': dockState === 'collapsed',
      'dock-right': dockSide === 'right',
      'dock-left': dockSide === 'left',
    }"
    @click="closeMenus"
    @mouseenter="handleContainerMouseEnter"
    @mouseleave="handleContainerMouseLeave"
  >
    <!-- 左侧：凸出的实体书签标签栏 -->
    <SidebarTabs
      :categories="state.categories"
      :active-index="state.active_index"
      :palettes="palettes"
      @select-category="handleSelectCategory"
      @tab-contextmenu="handleTabContextMenu"
      @open-new-menu="isNewCategoryMenuOpen = !isNewCategoryMenuOpen"
    />

    <!-- 右侧：便签主体卡片 -->
    <div
      id="sticky-note"
      :style="{
        backgroundColor: activePalette.bg,
        borderColor: activePalette.border,
        color: activePalette.text || '#1e293b',
      }"
    >
      <!-- 顶栏 Header -->
      <HeaderBar
        :title="currentCategory?.name || '待办清单'"
        :cat-type="currentCategory?.cat_type || 'todo'"
        :is-pinned="state.is_pinned"
        @toggle-more-menu="isMoreMenuOpen = !isMoreMenuOpen"
        @next-theme="handleNextTheme"
        @toggle-pin="handleTogglePin"
        @minimize="handleMinimize"
        @close="handleClose"
        @lock-secret="handleLockSecret"
      />

      <!-- 核心视图区域 -->
      <div class="zen-content-area">
        <!-- 待办清单 -->
        <TodoView
          v-if="currentCategory?.cat_type === 'todo'"
          :todo-items="currentCategory.todo_items"
          :is-completed-collapsed="currentCategory.is_completed_collapsed"
          @add-todo="handleAddTodo"
          @toggle-todo="handleToggleTodo"
          @delete-todo="handleDeleteTodo"
          @update-text="handleUpdateTodoText"
          @toggle-pin="handleToggleTodoPin"
          @open-time-picker="openTimePicker"
          @add-subtask="handleAddSubtask"
          @toggle-subtask="handleToggleSubtask"
          @delete-subtask="handleDeleteSubtask"
          @update-subtask-text="handleUpdateSubtaskText"
          @toggle-subtasks-collapsed="handleToggleSubtasksCollapsed"
          @toggle-completed-collapsed="handleToggleCompletedCollapsed"
          @clear-completed="handleClearCompleted"
        />

        <!-- 日程时间轴 -->
        <TimelineView
          v-else-if="currentCategory?.cat_type === 'timeline'"
          :groups="timelineGroups"
          :current-period="currentCategory.timeline_period || 'all'"
          :presets="timelinePresets"
          :categories="todoCategories"
          @update-period="handleUpdateTimelinePeriod"
          @toggle-todo="handleToggleTodo"
          @open-time-picker="openTimePicker"
          @add-timeline-item="handleAddTimelineItem"
          @move-todo-to-category="handleMoveTodoToCategory"
        />

        <!-- 记事便签 -->
        <MemoView
          v-else-if="currentCategory?.cat_type === 'normal'"
          :memo-text="currentCategory.memo_text"
          @update-memo="handleUpdateMemo"
        />

        <!-- 私密备忘 -->
        <SecretView
          v-else-if="currentCategory?.cat_type === 'secret'"
          :is-unlocked="currentCategory.is_unlocked"
          :has-pin="currentCategory.pin_is_set"
          :unlocked-text="unlockedSecretText"
          :error-msg="secretError"
          @unlock="handleUnlockSecret"
          @setup-pin="handleSetupSecretPin"
          @lock-now="handleLockSecret"
          @update-secret-text="handleUpdateSecretText"
        />
      </div>

      <!-- 便签底栏 Footer -->
      <footer class="zen-footer" data-tauri-drag-region @mousedown="handleFooterDrag">
        <span class="footer-stats" data-tauri-drag-region>{{ footerStats }}</span>

        <!-- 快捷格式工具条（仅待办分类显示） -->
        <div
          v-if="currentCategory?.cat_type === 'todo'"
          class="zen-footer-fmt"
          :class="{ 'is-live': hasActiveSelection }"
          @mousedown.prevent.stop
        >
          <button
            type="button"
            class="fmt-btn fmt-bold"
            title="加粗 (Ctrl+B)"
            @mousedown.prevent.stop
            @click.stop="applyFormat('bold')"
          >
            <b>B</b>
          </button>
          <button
            type="button"
            class="fmt-btn fmt-italic"
            title="斜体 (Ctrl+I)"
            @mousedown.prevent.stop
            @click.stop="applyFormat('italic')"
          >
            <i>I</i>
          </button>
          <button
            type="button"
            class="fmt-btn fmt-underline"
            title="下划实线 (Ctrl+U)"
            @mousedown.prevent.stop
            @click.stop="applyFormat('underline')"
          >
            <u>U</u>
          </button>
          <button
            type="button"
            class="fmt-btn fmt-wavy"
            title="波浪线 (Ctrl+Shift+U)"
            @mousedown.prevent.stop
            @click.stop="applyFormat('wavy')"
          >
            〰
          </button>
          <button
            type="button"
            class="fmt-btn fmt-strike"
            title="删除线 (Ctrl+Shift+S)"
            @mousedown.prevent.stop
            @click.stop="applyFormat('strike')"
          >
            <s>S</s>
          </button>
        </div>

        <span class="footer-brand" data-tauri-drag-region>Zen Sticky</span>
      </footer>

      <!-- 时间选择器抽屉 -->
      <TimePickerModal
        v-if="isTimePickerOpen"
        :initial-due="activeTodoDue"
        @close="isTimePickerOpen = false"
        @select-preset="handleSetDue"
        @confirm-due="handleSetDue"
        @clear-due="handleSetDue(null)"
      />

      <!-- 新建分类抽屉/菜单 -->
      <div v-if="isNewCategoryMenuOpen" class="new-tab-drawer" @click.stop>
        <div class="drawer-handle" @click="isNewCategoryMenuOpen = false"></div>
        <div class="new-tab-header">
          <span class="drawer-title">新建便签分类</span>
          <button class="btn-close-drawer" @click="isNewCategoryMenuOpen = false">&times;</button>
        </div>
        <div
          class="cat-type-grid"
          :class="{ 'has-secret-restore': isSecretTabHidden || isTimelineTabHidden }"
        >
          <button class="type-card type-todo" @click="handleCreateCategory('todo')">
            <span class="type-icon">📝</span>
            <div class="type-info">
              <span class="type-title">待办清单</span>
              <span class="type-desc">任务拆解与日程</span>
            </div>
          </button>
          <button class="type-card type-normal" @click="handleCreateCategory('normal')">
            <span class="type-icon">📖</span>
            <div class="type-info">
              <span class="type-title">便签记事</span>
              <span class="type-desc">Markdown 笔记</span>
            </div>
          </button>
          <button
            v-if="isTimelineTabHidden"
            class="type-card type-timeline"
            @click="handleToggleTimelineTab"
          >
            <span class="type-icon">📅</span>
            <div class="type-info">
              <span class="type-title">显示日程时间轴</span>
              <span class="type-desc">恢复左侧标签</span>
            </div>
          </button>
          <button
            v-if="isSecretTabHidden"
            class="type-card type-secret"
            @click="handleToggleSecretTab"
          >
            <span class="type-icon">🔒</span>
            <div class="type-info">
              <span class="type-title">显示私密备忘</span>
              <span class="type-desc">恢复左侧标签</span>
            </div>
          </button>
        </div>
      </div>

      <!-- 标签右键设置抽屉 (修改名称与主题) -->
      <div v-if="isEditTabDrawerOpen" class="edit-tab-drawer" @click.stop>
        <div class="drawer-handle" @click="closeEditTabDrawer"></div>
        <div class="drawer-header">
          <span class="drawer-title">设置标签「{{ editingCategory?.name || '便签' }}」</span>
          <button class="btn-close-drawer" @click="closeEditTabDrawer">&times;</button>
        </div>

        <!-- 标签名称输入 -->
        <div class="edit-field">
          <label class="field-label">标签名称</label>
          <div class="field-input-row">
            <input
              v-model="editTabName"
              type="text"
              maxlength="20"
              placeholder="请输入标签名称..."
              class="edit-name-input"
              @keydown.enter="handleSaveTabName"
            />
            <button class="btn-save-name" @click="handleSaveTabName">保存</button>
          </div>
        </div>

        <!-- 主题配色选择 -->
        <div class="edit-field">
          <div class="field-label-row">
            <label class="field-label">主题配色</label>
            <button class="btn-reset-theme" @click="handleResetDefaultTheme">恢复默认</button>
          </div>
          <div class="theme-palette-grid">
            <button
              v-for="(p, pIdx) in palettes"
              :key="p.id"
              class="theme-color-btn"
              :class="{ 'is-selected': pIdx === editingCategoryThemeIndex }"
              :style="{
                backgroundColor: p.bg,
                borderColor: p.border,
              }"
              :title="p.name"
              @click="handleSelectTabTheme(pIdx)"
            >
              <span class="theme-tab-dot" :style="{ backgroundColor: p.tab_color }"></span>
              <span class="theme-name-text" :style="{ color: p.text }">{{ p.name }}</span>
            </button>
          </div>
        </div>

        <!-- 唯一标签支持在抽屉中快速隐藏 -->
        <div
          v-if="editingCategory?.cat_type === 'timeline' || editingCategory?.cat_type === 'secret'"
          class="drawer-hide-section"
        >
          <button class="btn-drawer-hide" @click="handleHideFromDrawer">
            {{
              editingCategory?.cat_type === 'timeline'
                ? '📅 隐藏日程时间轴标签'
                : '🔒 隐藏私密备忘标签'
            }}
          </button>
        </div>
      </div>

      <!-- 更多操作菜单 -->
      <div v-if="isMoreMenuOpen" class="more-context-menu" @click.stop>
        <div class="menu-row" @click="handleToggleAutoHide">
          {{ isAutoHideEnabled ? '🧲 贴边自动隐藏 (已开启)' : '⬜ 贴边自动隐藏 (已关闭)' }}
        </div>
        <div class="menu-sep"></div>
        <div class="menu-row" @click="handleUndo">↩️ 撤销上一步 (Ctrl+Z)</div>
        <div class="menu-row" @click="handleExportBackup">📤 导出数据备份 (JSON)</div>
        <div class="menu-row" @click="triggerImport">📥 导入数据备份</div>
        <div class="menu-sep"></div>
        <!-- 时间轴与私密备忘录只提供隐藏/显示标签，不能删除 -->
        <template v-if="currentCategory?.cat_type === 'timeline'">
          <div class="menu-row text-warning" @click="handleToggleTimelineTab">
            📅 隐藏日程时间轴标签
          </div>
        </template>
        <template v-else-if="currentCategory?.cat_type === 'secret'">
          <div class="menu-row text-warning" @click="handleToggleSecretTab">
            🔒 隐藏私密备忘标签
          </div>
        </template>
        <template v-else>
          <div v-if="isTimelineTabHidden" class="menu-row" @click="handleToggleTimelineTab">
            📅 显示日程时间轴标签
          </div>
          <div v-if="isSecretTabHidden" class="menu-row" @click="handleToggleSecretTab">
            🔒 显示私密备忘标签
          </div>
          <div class="menu-row text-danger" @click="handleDeleteCategory">🗑️ 删除当前便签</div>
        </template>
      </div>

      <!-- 删除分类自定义确认弹窗 -->
      <div
        v-if="isDeleteConfirmOpen"
        class="confirm-modal-overlay"
        @click.self="isDeleteConfirmOpen = false"
      >
        <div class="confirm-modal-card" @click.stop>
          <div class="confirm-modal-header">
            <div class="confirm-icon-box">🗑️</div>
            <div class="confirm-title-area">
              <h4 class="confirm-title">删除便签「{{ currentCategory?.name || '当前分类' }}」？</h4>
              <p class="confirm-desc">此分类下的所有内容将被移除，可按 Ctrl+Z 撤销恢复。</p>
            </div>
          </div>
          <div class="confirm-actions">
            <button class="btn-modal btn-cancel" @click="isDeleteConfirmOpen = false">取消</button>
            <button class="btn-modal btn-danger-confirm" @click="confirmDeleteCategory">
              确认删除
            </button>
          </div>
        </div>
      </div>

      <input
        ref="fileInputRef"
        type="file"
        accept=".json"
        style="display: none"
        @change="handleImportFile"
      />

      <!-- Toast 撤销提示 -->
      <ToastContainer :toasts="toasts" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import HeaderBar from './components/HeaderBar.vue';
import SidebarTabs from './components/SidebarTabs.vue';
import TodoView from './components/TodoView.vue';
import TimelineView from './components/TimelineView.vue';
import MemoView from './components/MemoView.vue';
import SecretView from './components/SecretView.vue';
import TimePickerModal from './components/TimePickerModal.vue';
import ToastContainer, { type ToastItem } from './components/ToastContainer.vue';
import { api } from './api/tauri';
import type {
  AppState,
  Category,
  PaletteDef,
  Preset,
  DockSide,
  DockState,
  TimelineGroup,
} from './types';
import { todayLocalDateStr } from './lib/localdate';

// State
const state = ref<AppState>({
  schema_version: 3,
  categories: [],
  active_index: 0,
  is_pinned: false,
});
const palettes = ref<PaletteDef[]>([]);
const timelinePresets = ref<Preset[]>([]);
const timelineGroups = ref<TimelineGroup[]>([]);

// Edge Auto-Hide / Docking State
const isAutoHideEnabled = ref(localStorage.getItem('zen_auto_hide_enabled') !== 'false');
const dockSide = ref<DockSide>('none');
const dockState = ref<DockState>('expanded');
let collapseTimer: ReturnType<typeof setTimeout> | null = null;

// Modals / Menus
const isNewCategoryMenuOpen = ref(false);
const isMoreMenuOpen = ref(false);
const isTimePickerOpen = ref(false);
const isDeleteConfirmOpen = ref(false);
const isEditTabDrawerOpen = ref(false);
const editingCategoryIndex = ref<number>(0);
const editTabName = ref('');
const activeTodoIdForPicker = ref<string | null>(null);
const activeTodoDue = ref<string | null>(null);
const secretError = ref('');
const unlockedSecretText = ref('');
const fileInputRef = ref<HTMLInputElement | null>(null);
const toasts = ref<ToastItem[]>([]);
const hasActiveSelection = ref(false);

const currentCategory = computed(() => {
  if (!state.value.categories || state.value.categories.length === 0) return null;
  const idx = Math.min(state.value.active_index, state.value.categories.length - 1);
  return state.value.categories[idx];
});

const timelineCategory = computed(() => {
  return state.value.categories.find(c => c.cat_type === 'timeline');
});

const isTimelineTabHidden = computed(() => {
  return timelineCategory.value ? !!timelineCategory.value.is_hidden : false;
});

const secretCategory = computed(() => {
  return state.value.categories.find(c => c.cat_type === 'secret');
});

const isSecretTabHidden = computed(() => {
  return secretCategory.value ? !!secretCategory.value.is_hidden : true;
});

const todoCategories = computed(() => {
  return state.value.categories.filter(c => c.cat_type === 'todo');
});

const editingCategory = computed(() => {
  if (!state.value.categories || state.value.categories.length === 0) return null;
  const idx = Math.min(editingCategoryIndex.value, state.value.categories.length - 1);
  return state.value.categories[idx];
});

const editingCategoryThemeIndex = computed(() => {
  return editingCategory.value?.theme_index ?? 0;
});

const activePalette = computed<PaletteDef>(() => {
  const cat = currentCategory.value;
  if (!cat || palettes.value.length === 0) {
    return {
      id: 'pure_white',
      name: '极简白',
      tab_color: '#8b5cf6',
      bg: '#ffffff',
      border: '#e2e8f0',
      text: '#1e293b',
      is_dark: false,
    };
  }
  return palettes.value[cat.theme_index % palettes.value.length];
});

// 主题此前只以 inline style 作用在 #sticky-note 的 bg/border/color 上，theme.css 里的
// CSS 变量从不跟着变 —— 切到深色配色时子组件文字仍是浅色主题的 #1e293b，深色叠深色。
// 这里把当前配色同步成 CSS 变量，顺带让一直没人读的 is_dark 字段真正派上用场。
function syncPaletteVars(p: PaletteDef) {
  const root = document.documentElement.style;
  root.setProperty('--bg-app', p.bg);
  root.setProperty('--border-color', p.border);
  root.setProperty('--text-main', p.text || '#1e293b');
  root.setProperty('--tab-accent', p.tab_color);

  // 卡片与悬停底色是叠在 bg 之上的半透明层，明暗两种主题要用相反的方向：
  // 浅色主题压暗，深色主题提亮。
  root.setProperty(
    '--bg-card',
    p.is_dark ? 'rgba(255, 255, 255, 0.08)' : 'rgba(255, 255, 255, 0.85)'
  );
  root.setProperty('--bg-hover', p.is_dark ? 'rgba(255, 255, 255, 0.10)' : 'rgba(0, 0, 0, 0.05)');
  root.setProperty('--text-muted', p.is_dark ? 'rgba(255, 255, 255, 0.62)' : '#64748b');
  root.setProperty('--text-light', p.is_dark ? 'rgba(255, 255, 255, 0.40)' : '#94a3b8');
}

watch(activePalette, syncPaletteVars, { immediate: true });

// 时间轴的分桶与筛选由后端负责（datetime::classify + Period::matches，已有 16 个
// 测试）。前端曾自己写过一套，把 7 天以后的条目塞进「今日日程」，而且三个周期
// 药丸对有截止时间的条目完全不生效。这里只在时间轴处于活动状态时重新取数。
async function refreshTimelineGroups() {
  if (currentCategory.value?.cat_type !== 'timeline') return;
  try {
    timelineGroups.value = (await api.getTimelineGroups()) || [];
  } catch (err) {
    console.error('Timeline refresh failed:', err);
  }
}

// 监听私密便签解锁状态，当后端已解锁但前端尚未拉取明文时按需获取
async function syncSecretText() {
  const cat = currentCategory.value;
  if (cat?.cat_type === 'secret') {
    if (cat.is_unlocked) {
      if (!unlockedSecretText.value) {
        try {
          unlockedSecretText.value = await api.getSecretText();
        } catch (err) {
          console.warn('Failed to retrieve secret text:', err);
        }
      }
    } else {
      unlockedSecretText.value = '';
    }
  }
}

watch(
  () => [currentCategory.value?.id, currentCategory.value?.is_unlocked],
  () => {
    syncSecretText();
  },
  { immediate: true }
);

watch([state, currentCategory], refreshTimelineGroups, { deep: true, immediate: true });

const footerStats = computed(() => {
  const cat = currentCategory.value;
  if (!cat) return 'Zen Sticky';
  if (cat.cat_type === 'todo') {
    const total = (cat.todo_items || []).length;
    const done = (cat.todo_items || []).filter(i => i.completed).length;
    return `${done}/${total} 完成 · 拖拽排序 · 点击拆解`;
  }
  if (cat.cat_type === 'normal') {
    return `${(cat.memo_text || '').length} 字符 · Markdown 记事`;
  }
  if (cat.cat_type === 'secret') {
    return cat.is_unlocked ? '🔓 已解锁安全便签' : '🔒 私密加密保护中';
  }
  return 'Zen Sticky';
});

// Handlers
async function initData() {
  try {
    const res = await api.getInitialData();
    if (res) {
      state.value = res.state;
      palettes.value = res.palettes || [];
      // 数据损坏后静默回退是最不该静默的事，后端把告警带到首帧，这里提示出来。
      if (res.warning) {
        showToast(res.warning);
      }
    }
    timelinePresets.value = await api.getTimelinePresets();
  } catch (err) {
    console.error('Init failed:', err);
  }
}

async function handleSelectCategory(index: number) {
  if (state.value.active_index !== index) {
    unlockedSecretText.value = '';
    secretError.value = '';
  }
  state.value = await api.setActiveCategory(index);
}

async function handleTabContextMenu(cat: Category, index: number) {
  closeMenus();
  editingCategoryIndex.value = index;
  editTabName.value = cat.name;
  if (state.value.active_index !== index) {
    await handleSelectCategory(index);
  }
  isEditTabDrawerOpen.value = true;
}

function closeEditTabDrawer() {
  isEditTabDrawerOpen.value = false;
}

function handleHideFromDrawer() {
  const cat = editingCategory.value;
  closeEditTabDrawer();
  if (cat?.cat_type === 'timeline') {
    handleToggleTimelineTab();
  } else if (cat?.cat_type === 'secret') {
    handleToggleSecretTab();
  }
}

async function handleSaveTabName() {
  const trimmed = editTabName.value.trim();
  if (!trimmed) {
    showToast('标签名称不能为空');
    return;
  }
  state.value = await api.renameCategory(editingCategoryIndex.value, trimmed);
  showToast(`已重命名为「${trimmed}」`);
  isEditTabDrawerOpen.value = false;
}

async function handleSelectTabTheme(themeIndex: number) {
  state.value = await api.setCategoryTheme(editingCategoryIndex.value, themeIndex);
}

async function handleResetDefaultTheme() {
  const cat = editingCategory.value;
  if (!cat) return;
  // 默认主题映射：secret -> 6, timeline -> 2, 其它 -> 4
  let defaultIdx = 4;
  if (cat.cat_type === 'secret') defaultIdx = 6;
  else if (cat.cat_type === 'timeline') defaultIdx = 2;
  state.value = await api.setCategoryTheme(editingCategoryIndex.value, defaultIdx);
  showToast('已恢复默认主题配色');
}

watch(
  () => state.value.active_index,
  (newIdx, oldIdx) => {
    if (newIdx !== oldIdx) {
      unlockedSecretText.value = '';
      secretError.value = '';
    }
  }
);

async function handleNextTheme() {
  state.value = await api.nextTheme();
}

async function handleTogglePin() {
  const isPinned = await api.togglePin();
  state.value.is_pinned = isPinned;
  showToast(isPinned ? '已开启固定置顶' : '已取消固定置顶');
}

async function handleMinimize() {
  await api.minimizeWindow();
}

async function handleClose() {
  await api.closeWindow();
}

async function handleAddTodo(text: string) {
  state.value = await api.addTodo(text);
}

async function handleToggleTodo(id: string) {
  state.value = await api.toggleTodo(id);
}

async function handleDeleteTodo(id: string) {
  state.value = await api.deleteTodo(id);
}

async function handleUpdateTodoText(id: string, text: string) {
  state.value = await api.updateTodoText(id, text);
}

async function handleToggleTodoPin(id: string) {
  state.value = await api.toggleTodoPin(id);
}

async function handleAddSubtask(id: string) {
  state.value = await api.addSubtask(id);
}

async function handleToggleSubtask(id: string, subtaskId: string) {
  state.value = await api.toggleSubtask(id, subtaskId);
}

async function handleDeleteSubtask(id: string, subtaskId: string) {
  state.value = await api.deleteSubtask(id, subtaskId);
}

async function handleUpdateSubtaskText(id: string, subtaskId: string, text: string) {
  state.value = await api.updateSubtaskText(id, subtaskId, text);
}

async function handleToggleSubtasksCollapsed(id: string) {
  state.value = await api.toggleSubtasksCollapsed(id);
}

async function handleToggleCompletedCollapsed() {
  state.value = await api.toggleCompletedCollapsed();
}

async function handleClearCompleted() {
  state.value = await api.clearCompleted();
  showToast('已清空已完成待办', async () => {
    state.value = await api.undo();
  });
}

function openTimePicker(id: string, due: string | null) {
  activeTodoIdForPicker.value = id;
  activeTodoDue.value = due;
  isTimePickerOpen.value = true;
}

async function handleSetDue(due: string | null) {
  if (activeTodoIdForPicker.value) {
    state.value = await api.setTodoDue(activeTodoIdForPicker.value, due);
    isTimePickerOpen.value = false;
  }
}

async function handleUpdateTimelinePeriod(period: string) {
  state.value = await api.setTimelinePeriod(period);
}

async function handleAddTimelineItem(text: string, due: string | null) {
  const cat = state.value.categories.find(c => c.cat_type === 'todo');
  if (cat) {
    state.value = await api.addTimelineItem(cat.id, text, due);
  }
}

async function handleMoveTodoToCategory(todoId: string, targetCatId: string, catName: string) {
  state.value = await api.moveTodoToCategory(todoId, targetCatId);
  timelineGroups.value = await api.getTimelineGroups();
  showToast(`已移动到「${catName}」`);
}

async function handleUpdateMemo(text: string) {
  state.value = await api.updateMemo(text);
}

async function handleUnlockSecret(pin: string) {
  try {
    const text = await api.unlockSecret(pin);
    secretError.value = '';
    unlockedSecretText.value = text;
    if (currentCategory.value) {
      currentCategory.value.is_unlocked = true;
    }
  } catch (err: unknown) {
    secretError.value = String(err);
  }
}

async function handleLockSecret() {
  state.value = await api.lockSecret();
  unlockedSecretText.value = '';
  if (currentCategory.value) {
    currentCategory.value.is_unlocked = false;
  }
}

async function handleSetupSecretPin(pin: string) {
  try {
    // 从老版本迁移过来的正文还留在 memo_text 里（迁移不再替用户编默认 PIN）。
    // 首次设置时把它一并封进密文，否则用户会以为内容丢了。
    const existing = currentCategory.value?.memo_text || '';
    state.value = await api.setSecretPin(pin, existing);
    secretError.value = '';
    unlockedSecretText.value = existing;
    if (currentCategory.value) {
      currentCategory.value.is_unlocked = true;
    }
  } catch (err) {
    secretError.value = String(err);
  }
}

async function handleUpdateSecretText(text: string) {
  try {
    unlockedSecretText.value = text;
    await api.updateSecretMemo(text);
  } catch (err) {
    console.error(err);
  }
}

async function handleCreateCategory(kind: string) {
  state.value = await api.createCategory(kind);
  closeMenus();
}

function handleDeleteCategory() {
  closeMenus();
  if (!currentCategory.value) return;
  if (currentCategory.value.cat_type === 'timeline') {
    showToast('日程时间轴为唯一便签，只能隐藏标签，不能删除');
    return;
  }
  if (currentCategory.value.cat_type === 'secret') {
    showToast('私密备忘录为唯一便签，只能隐藏标签，不能删除');
    return;
  }
  if (state.value.categories.length <= 1) {
    showToast('至少需要保留一个便签分类');
    return;
  }
  isDeleteConfirmOpen.value = true;
}

async function confirmDeleteCategory() {
  isDeleteConfirmOpen.value = false;
  state.value = await api.deleteCategory(state.value.active_index);
  showToast('分类已删除', async () => {
    state.value = await api.undo();
  });
}

async function handleToggleTimelineTab() {
  closeMenus();
  try {
    const wasHidden = isTimelineTabHidden.value;
    state.value = await api.toggleTimelineTab();
    if (wasHidden) {
      showToast('已恢复显示日程时间轴标签');
    } else {
      showToast('已隐藏日程时间轴标签');
    }
  } catch (err: unknown) {
    showToast(`操作失败: ${err}`);
  }
}

async function handleToggleSecretTab() {
  closeMenus();
  try {
    const wasHidden = isSecretTabHidden.value;
    state.value = await api.toggleSecretTab();
    if (wasHidden) {
      showToast('已恢复显示私密备忘标签');
    } else {
      showToast('已隐藏私密备忘标签');
    }
  } catch (err: unknown) {
    showToast(`操作失败: ${err}`);
  }
}

async function handleUndo() {
  closeMenus();
  try {
    state.value = await api.undo();
    showToast('已撤销上一步操作');
  } catch (err: unknown) {
    showToast(String(err));
  }
}

/**
 * 上一次导出的 Blob URL。
 *
 * 不在 click() 之后立刻 revoke —— 下载是异步开始的，同步释放有取消下载的竞态。
 * 也不用 setTimeout 拖延（那又留下一个无人清理的句柄）。改为在下一次导出与
 * 组件卸载时回收：任一时刻最多存在一个，不再随导出次数无界增长。
 */
let lastExportUrl: string | null = null;

function releaseExportUrl() {
  if (lastExportUrl) {
    URL.revokeObjectURL(lastExportUrl);
    lastExportUrl = null;
  }
}

async function handleExportBackup() {
  closeMenus();
  releaseExportUrl();

  const anchor = document.createElement('a');
  try {
    const json = await api.exportBackup();
    const blob = new Blob([json], { type: 'application/json' });
    lastExportUrl = URL.createObjectURL(blob);
    anchor.href = lastExportUrl;
    // 文件名要用本地日期。toISOString() 是 UTC，UTC+8 凌晨导出会标成前一天。
    anchor.download = `zen_sticky_backup_${todayLocalDateStr()}.json`;
    anchor.style.display = 'none';
    document.body.appendChild(anchor);
    anchor.click();
    showToast('备份已成功导出！');
  } catch (err: unknown) {
    showToast(`导出失败: ${err}`);
  } finally {
    anchor.remove();
  }
}

function triggerImport() {
  closeMenus();
  fileInputRef.value?.click();
}

function handleImportFile(e: Event) {
  const target = e.target as HTMLInputElement;
  const file = target.files?.[0];
  if (!file) return;

  const reader = new FileReader();
  reader.onload = async evt => {
    try {
      state.value = await api.importBackup(String(evt.target?.result));
      showToast('备份数据已成功恢复！');
    } catch (err: unknown) {
      showToast(`导入失败: ${err}`);
    }
  };
  reader.readAsText(file);
}

function closeMenus() {
  isNewCategoryMenuOpen.value = false;
  isMoreMenuOpen.value = false;
  isEditTabDrawerOpen.value = false;
}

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

type FormatType = 'bold' | 'italic' | 'underline' | 'wavy' | 'strike' | 'code';

const FORMAT_WRAPPERS: Record<FormatType, [string, string]> = {
  bold: ['**', '**'],
  italic: ['*', '*'],
  underline: ['++', '++'],
  wavy: ['~', '~'],
  strike: ['~~', '~~'],
  code: ['`', '`'],
};

let lastActiveInputEl: HTMLInputElement | HTMLTextAreaElement | null = null;

function handleFocusIn(e: FocusEvent) {
  const target = e.target as HTMLElement | null;
  if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) {
    lastActiveInputEl = target as HTMLInputElement | HTMLTextAreaElement;
  }
}

function handleSelectionChange() {
  // 1. 检查 DOM / contenteditable 选区
  const sel = window.getSelection();
  if (sel && !sel.isCollapsed) {
    const text = sel.toString();
    if (text && text.trim().length > 0) {
      hasActiveSelection.value = true;
      return;
    }
  }

  // 2. 检查当前聚焦的 input / textarea 选区
  const active = document.activeElement as HTMLElement | null;
  if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) {
    const input = active as HTMLInputElement | HTMLTextAreaElement;
    if (
      typeof input.selectionStart === 'number' &&
      typeof input.selectionEnd === 'number' &&
      input.selectionStart !== input.selectionEnd
    ) {
      hasActiveSelection.value = true;
      return;
    }
  }

  // 3. 检查最近一次聚焦的 input / textarea 选区
  if (lastActiveInputEl && document.body.contains(lastActiveInputEl)) {
    if (
      typeof lastActiveInputEl.selectionStart === 'number' &&
      typeof lastActiveInputEl.selectionEnd === 'number' &&
      lastActiveInputEl.selectionStart !== lastActiveInputEl.selectionEnd
    ) {
      hasActiveSelection.value = true;
      return;
    }
  }

  hasActiveSelection.value = false;
}

function applyFormat(type: FormatType) {
  // 1. 优先检查当前是否有选中的页面文字（如直接在待办列表中框选文字）
  const sel = window.getSelection();
  if (sel && sel.rangeCount > 0 && !sel.isCollapsed) {
    const range = sel.getRangeAt(0);
    const ancestor = range.commonAncestorContainer;
    const editableContainer = (
      ancestor instanceof HTMLElement ? ancestor : ancestor.parentElement
    )?.closest('[contenteditable="true"]') as HTMLElement | null;

    if (editableContainer) {
      if (type === 'wavy') {
        const parentWavy = (sel.anchorNode?.parentElement?.closest('.wavy-underline') ||
          sel.focusNode?.parentElement?.closest('.wavy-underline')) as HTMLElement | null;

        if (parentWavy) {
          const text = parentWavy.textContent || '';
          parentWavy.replaceWith(document.createTextNode(text));
        } else {
          const u = document.createElement('u');
          u.className = 'wavy-underline';
          u.appendChild(range.extractContents());
          range.insertNode(u);
        }
      } else if (type === 'bold') {
        document.execCommand('bold');
      } else if (type === 'italic') {
        document.execCommand('italic');
      } else if (type === 'underline') {
        document.execCommand('underline');
      } else if (type === 'strike') {
        document.execCommand('strikeThrough');
      } else if (type === 'code') {
        const code = document.createElement('code');
        code.className = 'inline-code';
        code.appendChild(range.extractContents());
        range.insertNode(code);
      }

      // 触发 blur 使 TodoView 将更新后的 HTML 转换为 Markdown 并同步给后端
      editableContainer.dispatchEvent(new FocusEvent('blur', { bubbles: false }));
      return;
    }
  }

  // 2. 如果是在 input / textarea 中
  const [prefix, suffix] = FORMAT_WRAPPERS[type];
  let el = lastActiveInputEl;

  if (!el || !document.body.contains(el)) {
    const active = document.activeElement as HTMLElement | null;
    if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) {
      el = active as HTMLInputElement | HTMLTextAreaElement;
    } else {
      el = (document.querySelector('.todo-input-field') ||
        document.querySelector('.new-todo-input') ||
        document.querySelector('.memo-textarea') ||
        document.querySelector('.secret-textarea')) as
        HTMLInputElement | HTMLTextAreaElement | null;
    }
  }

  if (!el) return;

  el.focus();
  const start = el.selectionStart ?? 0;
  const end = el.selectionEnd ?? 0;
  const val = el.value;

  if (start !== end) {
    const selected = val.substring(start, end);
    let newVal: string;
    let newStart: number;
    let newEnd: number;

    if (
      selected.startsWith(prefix) &&
      selected.endsWith(suffix) &&
      selected.length >= prefix.length + suffix.length
    ) {
      const unwrapped = selected.slice(prefix.length, -suffix.length);
      newVal = val.substring(0, start) + unwrapped + val.substring(end);
      newStart = start;
      newEnd = start + unwrapped.length;
    } else {
      const wrapped = `${prefix}${selected}${suffix}`;
      newVal = val.substring(0, start) + wrapped + val.substring(end);
      newStart = start;
      newEnd = start + wrapped.length;
    }

    el.value = newVal;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.setSelectionRange(newStart, newEnd);
  } else {
    const placeholder = '内容';
    const insertion = `${prefix}${placeholder}${suffix}`;
    const newVal = val.substring(0, start) + insertion + val.substring(end);
    el.value = newVal;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.setSelectionRange(start + prefix.length, start + prefix.length + placeholder.length);
  }
}

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    closeMenus();
    isDeleteConfirmOpen.value = false;
    isTimePickerOpen.value = false;
    isEditTabDrawerOpen.value = false;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
    e.preventDefault();
    handleUndo();
  }
  if (e.ctrlKey || e.metaKey) {
    if (e.key.toLowerCase() === 'b') {
      e.preventDefault();
      applyFormat('bold');
    } else if (e.key.toLowerCase() === 'i') {
      e.preventDefault();
      applyFormat('italic');
    } else if (e.key.toLowerCase() === 'u') {
      e.preventDefault();
      if (e.shiftKey) {
        applyFormat('wavy');
      } else {
        applyFormat('underline');
      }
    } else if (e.shiftKey && (e.key.toLowerCase() === 's' || e.key.toLowerCase() === 'x')) {
      e.preventDefault();
      applyFormat('strike');
    }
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

async function handleContainerMouseEnter() {
  if (collapseTimer) {
    clearTimeout(collapseTimer);
    collapseTimer = null;
  }
  if (dockSide.value !== 'none' && dockState.value === 'collapsed') {
    dockState.value = 'expanded';
    await api.setWindowDockState(dockSide.value, 'expanded');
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

  if (
    !isNewCategoryMenuOpen.value &&
    !isMoreMenuOpen.value &&
    !isTimePickerOpen.value &&
    !isInputFocused
  ) {
    scheduleCollapse(400);
  }
}

function scheduleCollapse(delay = 400) {
  if (collapseTimer) {
    clearTimeout(collapseTimer);
  }
  collapseTimer = setTimeout(async () => {
    if (dockSide.value !== 'none' && isAutoHideEnabled.value) {
      dockState.value = 'collapsed';
      await api.setWindowDockState(dockSide.value, 'collapsed');
    }
  }, delay);
}

async function handleToggleAutoHide() {
  isAutoHideEnabled.value = !isAutoHideEnabled.value;
  localStorage.setItem('zen_auto_hide_enabled', isAutoHideEnabled.value ? 'true' : 'false');
  if (!isAutoHideEnabled.value) {
    dockSide.value = 'none';
    dockState.value = 'expanded';
    await api.setWindowDockState('right', 'expanded');
    showToast('已关闭贴边自动隐藏');
  } else {
    showToast('已开启贴边自动隐藏');
    checkDockPosition();
  }
}

let mouseUpTimer: ReturnType<typeof setTimeout> | null = null;

function handleWindowMouseUp() {
  // 句柄要存下来：窗口内任意一次点击都会排一个 300ms 的检查，
  // 卸载时若不清理就会在组件消失后继续跑。
  if (mouseUpTimer) clearTimeout(mouseUpTimer);
  mouseUpTimer = setTimeout(checkDockPosition, 300);
}

let unlistenMoved: (() => void) | null = null;
let unlistenStateRefreshed: UnlistenFn | null = null;
let moveDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let initialDockTimer: ReturnType<typeof setTimeout> | null = null;

onMounted(async () => {
  initData();
  window.addEventListener('keydown', handleKeydown);
  window.addEventListener('mouseup', handleWindowMouseUp);
  window.addEventListener('mouseup', handleSelectionChange);
  window.addEventListener('keyup', handleSelectionChange);
  window.addEventListener('focusin', handleFocusIn);
  window.addEventListener('select', handleSelectionChange, true);
  window.addEventListener('input', handleSelectionChange, true);
  document.addEventListener('selectionchange', handleSelectionChange);

  try {
    const win = getCurrentWebviewWindow();
    if (win) {
      unlistenMoved = await win.onMoved(() => {
        if (moveDebounceTimer) clearTimeout(moveDebounceTimer);
        moveDebounceTimer = setTimeout(() => {
          checkDockPosition();
        }, 200);
      });
    }
  } catch (e) {
    console.warn('onMoved listener failed:', e);
  }

  try {
    unlistenStateRefreshed = await listen<AppState>('state-refreshed', event => {
      if (event.payload) {
        state.value = event.payload;
        showToast('已同步最新状态');
      }
    });
  } catch (e) {
    console.warn('state-refreshed listener failed:', e);
  }

  // 初始检测贴边
  initialDockTimer = setTimeout(checkDockPosition, 600);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  window.removeEventListener('mouseup', handleWindowMouseUp);
  window.removeEventListener('mouseup', handleSelectionChange);
  window.removeEventListener('keyup', handleSelectionChange);
  window.removeEventListener('focusin', handleFocusIn);
  window.removeEventListener('select', handleSelectionChange, true);
  window.removeEventListener('input', handleSelectionChange, true);
  document.removeEventListener('selectionchange', handleSelectionChange);
  if (unlistenMoved) unlistenMoved();
  if (unlistenStateRefreshed) unlistenStateRefreshed();
  if (collapseTimer) clearTimeout(collapseTimer);
  if (moveDebounceTimer) clearTimeout(moveDebounceTimer);
  if (mouseUpTimer) clearTimeout(mouseUpTimer);
  if (initialDockTimer) clearTimeout(initialDockTimer);
  for (const timer of toastTimers.values()) clearTimeout(timer);
  toastTimers.clear();
  releaseExportUrl();
});
</script>

<style scoped>
#main-container {
  width: 100%;
  height: 100vh;
  display: flex;
  align-items: stretch;
  background: transparent;
  padding: 4px;
  overflow: hidden;
  position: relative;
}

#main-container.dock-left {
  padding-left: 0;
}

#main-container.dock-right {
  padding-right: 0;
}

#main-container.dock-left.is-collapsed #sticky-note {
  display: none;
}

#sticky-note {
  flex: 1;
  height: 100%;
  border-radius: 12px;
  border: 1px solid var(--border-color);
  box-shadow: -2px 4px 18px rgba(0, 0, 0, 0.08);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  position: relative;
  z-index: 10;
  transition:
    background-color 0.2s ease,
    border-color 0.2s ease,
    transform 0.22s cubic-bezier(0.16, 1, 0.3, 1),
    opacity 0.2s ease;
}

.zen-content-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.zen-footer {
  height: 22px;
  min-height: 22px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px;
  border-top: 1px solid rgba(0, 0, 0, 0.04);
  background: transparent;
  font-size: 9px;
  color: #94a3b8;
  cursor: move;
}

.footer-stats {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.zen-footer-fmt {
  display: flex;
  align-items: center;
  gap: 1px;
  -webkit-app-region: no-drag;
  app-region: no-drag;
  background: rgba(0, 0, 0, 0.04);
  padding: 1px 3px;
  border-radius: 4px;
  border: 1px solid rgba(0, 0, 0, 0.05);
  opacity: 0;
  pointer-events: none;
  transform: translateY(2px);
  transition:
    opacity 0.15s ease,
    transform 0.15s ease;
}

.zen-footer:hover .zen-footer-fmt,
.zen-footer-fmt.is-live {
  opacity: 1 !important;
  pointer-events: auto !important;
  transform: translateY(0) !important;
}

.fmt-btn {
  width: 17px;
  height: 16px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  background: transparent;
  color: #64748b;
  font-size: 10px;
  border-radius: 3px;
  cursor: pointer;
  padding: 0;
  line-height: 1;
  transition: all 0.1s ease;
  -webkit-app-region: no-drag;
  app-region: no-drag;
}

.fmt-btn:hover {
  background: rgba(139, 92, 246, 0.15);
  color: #7c3aed;
  transform: scale(1.08);
}

.fmt-btn:active {
  transform: scale(0.95);
}

.fmt-btn.fmt-wavy {
  font-size: 9px;
  color: #f43f5e;
}

.fmt-btn.fmt-wavy:hover {
  background: rgba(244, 63, 94, 0.15);
  color: #e11d48;
}

.fmt-btn.fmt-bold {
  font-weight: 800;
  font-size: 10px;
}

.fmt-btn.fmt-italic {
  font-family: serif;
  font-style: italic;
  font-size: 10.5px;
}

.fmt-btn.fmt-code {
  font-family: monospace;
  font-size: 11px;
  font-weight: 700;
}

.footer-brand {
  font-weight: 600;
  opacity: 0.7;
}

/* 新建分类抽屉 */
.new-tab-drawer {
  position: absolute;
  left: 6px;
  right: 6px;
  bottom: 24px;
  background: #ffffff;
  border: 1px solid rgba(139, 92, 246, 0.3);
  border-radius: 12px;
  padding: 8px 10px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.15);
  z-index: 60;
  display: flex;
  flex-direction: column;
  gap: 6px;
  animation: slide-up 0.2s cubic-bezier(0.16, 1, 0.3, 1);
}

.drawer-handle {
  width: 24px;
  height: 3px;
  border-radius: 9999px;
  background: #cbd5e1;
  margin: 0 auto;
  cursor: pointer;
}

.new-tab-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.drawer-title {
  font-size: 11px;
  font-weight: 700;
  color: #1e293b;
}

/* 标签右键设置抽屉 */
.edit-tab-drawer {
  position: absolute;
  left: 6px;
  right: 6px;
  bottom: 24px;
  background: #ffffff;
  border: 1px solid rgba(139, 92, 246, 0.3);
  border-radius: 12px;
  padding: 10px 12px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.15);
  z-index: 60;
  display: flex;
  flex-direction: column;
  gap: 8px;
  animation: slide-up 0.2s cubic-bezier(0.16, 1, 0.3, 1);
}

.edit-field {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.field-label-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.field-label {
  font-size: 10px;
  font-weight: 700;
  color: #475569;
}

.btn-reset-theme {
  border: none;
  background: transparent;
  font-size: 9.5px;
  color: #8b5cf6;
  font-weight: 600;
  cursor: pointer;
  padding: 1px 4px;
  border-radius: 4px;
  transition: all 0.1s ease;
}

.btn-reset-theme:hover {
  background: #f5f3ff;
  color: #7c3aed;
}

.field-input-row {
  display: flex;
  gap: 6px;
  align-items: center;
}

.edit-name-input {
  flex: 1;
  height: 28px;
  padding: 0 8px;
  border: 1px solid #cbd5e1;
  border-radius: 6px;
  font-size: 11px;
  color: #1e293b;
  outline: none;
  background: #f8fafc;
  transition: all 0.15s ease;
}

.edit-name-input:focus {
  border-color: #8b5cf6;
  background: #ffffff;
  box-shadow: 0 0 0 2px rgba(139, 92, 246, 0.15);
}

.btn-save-name {
  height: 28px;
  padding: 0 10px;
  border: none;
  border-radius: 6px;
  background: #8b5cf6;
  color: #ffffff;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: all 0.12s ease;
}

.btn-save-name:hover {
  background: #7c3aed;
}

.theme-palette-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(62px, 1fr));
  gap: 4px;
  margin-top: 2px;
}

.theme-color-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 6px;
  border-radius: 6px;
  border: 1.5px solid transparent;
  cursor: pointer;
  font-size: 9.5px;
  font-weight: 600;
  transition: all 0.12s ease;
  position: relative;
}

.theme-color-btn:hover {
  transform: translateY(-1px);
  box-shadow: 0 2px 6px rgba(0, 0, 0, 0.08);
}

.theme-color-btn.is-selected {
  border-color: #8b5cf6 !important;
  box-shadow: 0 0 0 1.5px #8b5cf6;
}

.theme-tab-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}

.theme-name-text {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.btn-close-drawer {
  border: none;
  background: transparent;
  font-size: 14px;
  color: #94a3b8;
  cursor: pointer;
}

.cat-type-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
}

.type-card {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 8px;
  border-radius: 8px;
  border: 1px solid rgba(0, 0, 0, 0.08);
  background: #f8fafc;
  cursor: pointer;
  text-align: left;
  transition: all 0.12s ease;
}

.type-card:hover {
  background: #f5f3ff;
  border-color: #a78bfa;
}

.type-icon {
  font-size: 16px;
}

.type-info {
  display: flex;
  flex-direction: column;
}

.type-title {
  font-size: 10.5px;
  font-weight: 700;
  color: #1e293b;
}

.type-desc {
  font-size: 8px;
  color: #64748b;
}

.type-timeline {
  background: #f0fdf4;
}

.type-timeline:hover {
  background: #dcfce7;
  border-color: #4ade80;
}

.drawer-hide-section {
  display: flex;
  justify-content: flex-end;
  margin-top: 2px;
  border-top: 1px solid rgba(0, 0, 0, 0.05);
  padding-top: 6px;
}

.btn-drawer-hide {
  background: #fef2f2;
  color: #ef4444;
  border: 1px solid rgba(239, 68, 68, 0.25);
  border-radius: 6px;
  padding: 4px 10px;
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.12s ease;
}

.btn-drawer-hide:hover {
  background: #fee2e2;
  color: #dc2626;
  border-color: rgba(220, 38, 38, 0.4);
}

/* 更多菜单 */
.more-context-menu {
  position: absolute;
  top: 34px;
  right: 8px;
  background: #ffffff;
  border: 1px solid rgba(0, 0, 0, 0.08);
  border-radius: 8px;
  padding: 4px;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.12);
  z-index: 70;
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 140px;
}

.menu-row {
  font-size: 10.5px;
  padding: 4px 8px;
  border-radius: 4px;
  cursor: pointer;
  color: #1e293b;
  transition: all 0.1s ease;
}

.menu-row:hover {
  background: #f1f5f9;
}

.menu-row.text-danger:hover {
  background: #fee2e2;
  color: #e11d48;
}

.menu-row.text-warning:hover {
  background: #fef3c7;
  color: #d97706;
}

.type-card.type-secret {
  grid-column: span 2;
  background: #fff1f2;
  border-color: #fecdd3;
}

.type-card.type-secret:hover {
  background: #ffe4e6;
  border-color: #f43f5e;
}

.menu-sep {
  height: 1px;
  background: rgba(0, 0, 0, 0.06);
  margin: 2px 0;
}

@keyframes slide-up {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

/* 自定义确认删除弹窗 */
.confirm-modal-overlay {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(15, 23, 42, 0.35);
  backdrop-filter: blur(4px);
  -webkit-backdrop-filter: blur(4px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  z-index: 90;
  animation: fade-in 0.15s ease-out;
}

.confirm-modal-card {
  background: #ffffff;
  border-radius: 12px;
  padding: 14px 16px;
  box-shadow:
    0 10px 25px -5px rgba(0, 0, 0, 0.18),
    0 8px 10px -6px rgba(0, 0, 0, 0.1);
  border: 1px solid rgba(0, 0, 0, 0.08);
  width: 100%;
  max-width: 250px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  animation: scale-up 0.18s cubic-bezier(0.16, 1, 0.3, 1);
}

.confirm-modal-header {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.confirm-icon-box {
  font-size: 20px;
  line-height: 1;
  flex-shrink: 0;
  padding-top: 1px;
}

.confirm-title-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.confirm-title {
  font-size: 11.5px;
  font-weight: 700;
  color: #1e293b;
  line-height: 1.3;
}

.confirm-desc {
  font-size: 9.5px;
  color: #64748b;
  line-height: 1.4;
}

.confirm-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 2px;
}

.btn-modal {
  padding: 5px 12px;
  border-radius: 6px;
  font-size: 10.5px;
  font-weight: 600;
  cursor: pointer;
  border: 1px solid transparent;
  transition: all 0.15s ease;
}

.btn-cancel {
  background: #f1f5f9;
  color: #475569;
  border-color: #e2e8f0;
}

.btn-cancel:hover {
  background: #e2e8f0;
  color: #1e293b;
}

.btn-danger-confirm {
  background: #f43f5e;
  color: #ffffff;
}

.btn-danger-confirm:hover {
  background: #e11d48;
}

@keyframes fade-in {
  from {
    opacity: 0;
  }
  to {
    opacity: 1;
  }
}

@keyframes scale-up {
  from {
    opacity: 0;
    transform: scale(0.92) translateY(4px);
  }
  to {
    opacity: 1;
    transform: scale(1) translateY(0);
  }
}
</style>
