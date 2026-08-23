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
          :current-scope="currentCategory.timeline_scope || 'all'"
          :presets="timelinePresets"
          :categories="todoCategories"
          @update-period="handleUpdateTimelinePeriod"
          @update-scope="handleUpdateTimelineScope"
          @toggle-todo="handleToggleTodo"
          @open-time-picker="openTimePicker"
          @add-timeline-item="handleAddTimelineItem"
          @move-todo-to-category="handleMoveTodoToCategory"
        />

        <!-- 记事便签 -->
        <MemoView
          v-else-if="currentCategory?.cat_type === 'normal'"
          ref="memoViewRef"
          :cat-id="currentCategory.id"
          :memo-text="currentCategory.memo_text"
          @update-memo="handleUpdateMemo"
        />

        <!-- 私密备忘 -->
        <SecretView
          v-else-if="currentCategory?.cat_type === 'secret'"
          ref="secretViewRef"
          :cat-id="currentCategory.id"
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

      <!--
        导出确认弹窗。只在存在已设 PIN 的私密便签时出现 —— 密文信封是一份可离线爆破
        的材料，带不带走必须由用户明确选，默认不带。
      -->
      <div
        v-if="isExportConfirmOpen"
        class="confirm-modal-overlay"
        @click.self="isExportConfirmOpen = false"
      >
        <div class="confirm-modal-card" @click.stop>
          <div class="confirm-modal-header">
            <div class="confirm-icon-box">📤</div>
            <div class="confirm-title-area">
              <h4 class="confirm-title">导出数据备份</h4>
              <p class="confirm-desc">待办、日程与记事内容都会写进这个 JSON 文件。</p>
            </div>
          </div>

          <label class="export-option">
            <input v-model="includeSecretsInExport" type="checkbox" />
            <span class="export-option-text">
              <strong>包含私密便签内容（密文）</strong>
              <span class="export-option-hint">
                {{
                  includeSecretsInExport
                    ? '文件里的私密内容只靠你的 PIN 保护，且不受应用内的错误次数限制，请不要放在网盘或聊天里。'
                    : '不勾选时私密便签会以「未设置 PIN」的空白状态导回，其余内容不受影响。'
                }}
              </span>
            </span>
          </label>

          <div class="confirm-actions">
            <button class="btn-modal btn-cancel" @click="isExportConfirmOpen = false">取消</button>
            <button class="btn-modal btn-primary-confirm" @click="confirmExportBackup">导出</button>
          </div>
        </div>
      </div>

      <!-- 托盘「重置为初始数据」的确认弹窗：这一步会清空全部便签，不能无声执行 -->
      <div
        v-if="isResetConfirmOpen"
        class="confirm-modal-overlay"
        @click.self="isResetConfirmOpen = false"
      >
        <div class="confirm-modal-card" @click.stop>
          <div class="confirm-modal-header">
            <div class="confirm-icon-box">♻️</div>
            <div class="confirm-title-area">
              <h4 class="confirm-title">重置为初始数据？</h4>
              <p class="confirm-desc">
                当前所有便签内容会被替换成示例数据，包括私密备忘录的密文。可按 Ctrl+Z 撤销恢复。
              </p>
            </div>
          </div>
          <div class="confirm-actions">
            <button class="btn-modal btn-cancel" @click="isResetConfirmOpen = false">取消</button>
            <button class="btn-modal btn-danger-confirm" @click="confirmResetToSeed">
              确认重置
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
import { api, onSaveFailure } from './api/tauri';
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
const isResetConfirmOpen = ref(false);
const isExportConfirmOpen = ref(false);
/** 导出时是否一起带走私密便签的密文。每次都从"不带"开始，不记住上次的选择。 */
const includeSecretsInExport = ref(false);
const isEditTabDrawerOpen = ref(false);
const editingCategoryIndex = ref<number>(0);
const editTabName = ref('');
const activeTodoIdForPicker = ref<string | null>(null);
const activeTodoDue = ref<string | null>(null);
const secretError = ref('');
const unlockedSecretText = ref('');

/** 编辑器组件的句柄，只用来在切换便签前逼出防抖里欠着的那次写入。 */
type FlushableView = { flushPending: () => void };
const memoViewRef = ref<FlushableView | null>(null);
const secretViewRef = ref<FlushableView | null>(null);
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

/** 有没有已经设过 PIN 的私密便签 —— 只有这时导出才需要问一句。 */
const hasSealedSecret = computed(() =>
  state.value.categories.some(c => c.cat_type === 'secret' && c.pin_is_set)
);

// 标签栏只渲染 !is_hidden 的分类，所以"还剩几个分类"要按可见数算，不能按总数算。
const visibleCategoryCount = computed(() => {
  return state.value.categories.filter(c => !c.is_hidden).length;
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

/** 把后端抛出的东西压成一行能放进 toast 的文字。 */
function errText(err: unknown): string {
  if (err instanceof Error) return err.message;
  return typeof err === 'string' ? err : String(err);
}

/**
 * 所有「调命令换状态」的写操作都走这里。
 *
 * 此前这些处理器是裸的 state.value = await api.xxx()。命令一旦 reject —— IPC 出错、
 * 后端 panic、参数不合法 —— Vue 并不会 await 事件处理器返回的 promise，异常只剩一条
 * unhandledrejection：界面既不更新也不报错，用户看到的是「点了没反应」，却以为改动
 * 已经生效。返回值表示成功与否，好让调用方决定后续动作（关抽屉、弹提示、挂撤销）
 * 要不要继续。
 */
async function applyState(action: () => Promise<AppState>, hint: string): Promise<boolean> {
  try {
    state.value = await action();
    return true;
  } catch (err) {
    console.error(hint, err);
    showToast(hint + '：' + errText(err));
    return false;
  }
}

/**
 * 最近一次防抖写入的落地承诺。
 *
 * 切换便签之前必须等它落地。`set_active_category` 会把离开的私密分类立刻上锁并扔掉
 * 会话密钥，此时才排到队的那次加密写入只能拿到「尚未解锁或会话已过期」，最后一段
 * 输入就这么没了。备忘正文同理：迟到的写入现在带着 id 不会串到别的便签上，但它仍然
 * 应该在用户看到新便签之前落盘。
 */
let pendingWrite: Promise<unknown> = Promise.resolve();

/** 把一次写入挂到等待队列上。失败已由各自的 handler 报出，这里只关心它结束没有。 */
function trackPendingWrite<T>(p: Promise<T>): Promise<T> {
  pendingWrite = p.catch(() => undefined);
  return p;
}

async function handleSelectCategory(index: number) {
  if (state.value.active_index !== index) {
    // 顺序要紧：先逼出欠下的那次写入（此刻私密分类还解锁着），等它落地，再清明文。
    memoViewRef.value?.flushPending();
    secretViewRef.value?.flushPending();
    await pendingWrite;
    unlockedSecretText.value = '';
    secretError.value = '';
  }
  await applyState(() => api.setActiveCategory(index), '切换便签失败');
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
  const ok = await applyState(
    () => api.renameCategory(editingCategoryIndex.value, trimmed),
    '重命名失败'
  );
  if (!ok) return;
  showToast(`已重命名为「${trimmed}」`);
  isEditTabDrawerOpen.value = false;
}

async function handleSelectTabTheme(themeIndex: number) {
  await applyState(
    () => api.setCategoryTheme(editingCategoryIndex.value, themeIndex),
    '切换配色失败'
  );
}

async function handleResetDefaultTheme() {
  const cat = editingCategory.value;
  if (!cat) return;
  // 默认主题映射：secret -> 6, timeline -> 2, 其它 -> 4
  let defaultIdx = 4;
  if (cat.cat_type === 'secret') defaultIdx = 6;
  else if (cat.cat_type === 'timeline') defaultIdx = 2;
  const ok = await applyState(
    () => api.setCategoryTheme(editingCategoryIndex.value, defaultIdx),
    '恢复默认配色失败'
  );
  if (ok) showToast('已恢复默认主题配色');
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
  await applyState(() => api.nextTheme(), '切换主题失败');
}

async function handleTogglePin() {
  try {
    const isPinned = await api.togglePin();
    state.value.is_pinned = isPinned;
    showToast(isPinned ? '已开启固定置顶' : '已取消固定置顶');
  } catch (err) {
    // 失败时不能翻转本地开关：那会让界面显示已置顶，而窗口并没有置顶。
    showToast('置顶切换失败：' + errText(err));
  }
}

async function handleMinimize() {
  try {
    await api.minimizeWindow();
  } catch (err) {
    showToast('最小化失败：' + errText(err));
  }
}

async function handleClose() {
  try {
    await api.closeWindow();
  } catch (err) {
    showToast('收起窗口失败：' + errText(err));
  }
}

async function handleAddTodo(text: string) {
  await applyState(() => api.addTodo(text), '添加待办失败');
}

async function handleToggleTodo(id: string) {
  await applyState(() => api.toggleTodo(id), '勾选待办失败');
}

async function handleDeleteTodo(id: string) {
  await applyState(() => api.deleteTodo(id), '删除待办失败');
}

async function handleUpdateTodoText(id: string, text: string) {
  await applyState(() => api.updateTodoText(id, text), '保存待办内容失败');
}

async function handleToggleTodoPin(id: string) {
  await applyState(() => api.toggleTodoPin(id), '置顶待办失败');
}

async function handleAddSubtask(id: string) {
  await applyState(() => api.addSubtask(id), '添加子任务失败');
}

async function handleToggleSubtask(id: string, subtaskId: string) {
  await applyState(() => api.toggleSubtask(id, subtaskId), '勾选子任务失败');
}

async function handleDeleteSubtask(id: string, subtaskId: string) {
  await applyState(() => api.deleteSubtask(id, subtaskId), '删除子任务失败');
}

async function handleUpdateSubtaskText(id: string, subtaskId: string, text: string) {
  await applyState(() => api.updateSubtaskText(id, subtaskId, text), '保存子任务内容失败');
}

async function handleToggleSubtasksCollapsed(id: string) {
  await applyState(() => api.toggleSubtasksCollapsed(id), '折叠子任务失败');
}

async function handleToggleCompletedCollapsed() {
  await applyState(() => api.toggleCompletedCollapsed(), '折叠已完成失败');
}

async function handleClearCompleted() {
  const ok = await applyState(() => api.clearCompleted(), '清空已完成失败');
  if (!ok) return;
  showToast('已清空已完成待办', async () => {
    await applyState(() => api.undo(), '撤销失败');
  });
}

function openTimePicker(id: string, due: string | null) {
  activeTodoIdForPicker.value = id;
  activeTodoDue.value = due;
  isTimePickerOpen.value = true;
}

async function handleSetDue(due: string | null) {
  if (activeTodoIdForPicker.value) {
    const id = activeTodoIdForPicker.value;
    const ok = await applyState(() => api.setTodoDue(id, due), '设置截止时间失败');
    if (ok) isTimePickerOpen.value = false;
  }
}

async function handleUpdateTimelinePeriod(period: string) {
  await applyState(() => api.setTimelinePeriod(period), '切换时间范围失败');
}

async function handleUpdateTimelineScope(scope: string) {
  await applyState(() => api.setTimelineScope(scope), '切换来源分类失败');
}

async function handleAddTimelineItem(text: string, due: string | null) {
  const cat = state.value.categories.find(c => c.cat_type === 'todo');
  if (cat) {
    await applyState(() => api.addTimelineItem(cat.id, text, due), '添加日程失败');
  }
}

async function handleMoveTodoToCategory(todoId: string, targetCatId: string, catName: string) {
  const ok = await applyState(() => api.moveTodoToCategory(todoId, targetCatId), '移动待办失败');
  if (!ok) return;
  await refreshTimelineGroups();
  showToast(`已移动到「${catName}」`);
}

async function handleUpdateMemo(catId: string, text: string) {
  await trackPendingWrite(applyState(() => api.updateMemo(catId, text), '保存备忘内容失败'));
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
    secretError.value = errText(err);
  }
}

async function handleLockSecret() {
  // 上锁失败也要清掉前端明文：宁可让用户多解锁一次，也不要让界面继续展示一段
  // 它以为已经锁上的内容。
  const ok = await applyState(() => api.lockSecret(), '上锁失败');
  unlockedSecretText.value = '';
  if (!ok) return;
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
    secretError.value = errText(err);
  }
}

async function handleUpdateSecretText(catId: string, text: string) {
  // 乐观更新在这里是必要的：编辑器内容是 unlockedText 的镜像，失败时不能回退它 ——
  // 600ms 防抖落地时用户往往已经继续在打字，回退会清掉更新的输入并跳动光标；分类
  // 若已上锁，回退更等于把明文重新塞回一个已上锁的界面。所以失败时保留输入，
  // 但必须把失败大声说出来。
  unlockedSecretText.value = text;
  try {
    await trackPendingWrite(api.updateSecretMemo(catId, text));
    secretError.value = '';
  } catch (err) {
    // 典型场景：托盘上锁之后仍有一个 600ms 防抖排在队列里，落地时后端已经上锁，
    // update_secret_memo 返回 Err。此前这里只有 console.error —— 界面照旧显示内容
    // 已保存，那段编辑却永久丢失，且用户毫不知情。
    secretError.value = `内容未能加密保存：${err}`;
    showToast(`私密内容保存失败，请重新解锁后再试：${err}`);
  }
}

async function handleCreateCategory(kind: string) {
  await applyState(() => api.createCategory(kind), '新建便签失败');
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
  if (visibleCategoryCount.value <= 1) {
    // 此前判的是总数。剩下的两个可能都是隐藏的唯一分类，那一删标签栏就空了。
    showToast('至少需要保留一个可见的便签分类');
    return;
  }
  isDeleteConfirmOpen.value = true;
}

async function confirmDeleteCategory() {
  isDeleteConfirmOpen.value = false;
  const before = state.value.categories.length;
  const ok = await applyState(() => api.deleteCategory(state.value.active_index), '删除便签失败');
  if (!ok) return;
  if (state.value.categories.length === before) {
    // 后端拒绝了（唯一分类，或删完一个可见标签都不剩）。此前这里无条件提示"分类已删除"
    // 并挂上撤销 —— 那个撤销会弹掉更早一次合法操作的快照，一次失败的删除反而回退了
    // 别的东西。
    showToast('无法删除：至少需要保留一个可见的便签分类');
    return;
  }
  showToast('分类已删除', async () => {
    await applyState(() => api.undo(), '撤销失败');
  });
}

async function handleToggleTimelineTab() {
  closeMenus();
  try {
    const wasHidden = isTimelineTabHidden.value;
    state.value = await api.toggleTimelineTab();
    // 提示按后端返回的实际结果来说，而不是按点击前的意图 —— 隐藏最后一个可见标签
    // 会被拒绝，此时状态没变。
    if (isTimelineTabHidden.value === wasHidden) {
      showToast('至少需要保留一个可见的便签标签，无法隐藏');
    } else if (wasHidden) {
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
    if (isSecretTabHidden.value === wasHidden) {
      showToast('至少需要保留一个可见的便签标签，无法隐藏');
    } else if (wasHidden) {
      showToast('已恢复显示私密备忘标签');
    } else {
      showToast('已隐藏私密备忘标签');
    }
  } catch (err: unknown) {
    showToast(`操作失败: ${err}`);
  }
}

/**
 * 托盘调试菜单里的「重置为初始数据」。
 *
 * 托盘只发一个请求事件，落地的重置在这里等用户确认之后再调命令 —— 后端那条命令走
 * mutate_and_save，所以撤销栈里会留下重置前的快照。
 */
async function confirmResetToSeed() {
  isResetConfirmOpen.value = false;
  unlockedSecretText.value = '';
  secretError.value = '';
  const ok = await applyState(() => api.resetToSeed(), '重置失败');
  if (!ok) return;
  showToast('已重置为初始数据', async () => {
    await applyState(() => api.undo(), '撤销失败');
  });
}

async function handleUndo() {
  closeMenus();
  try {
    state.value = await api.undo();
    showToast('已撤销上一步操作');
  } catch (err: unknown) {
    showToast(errText(err));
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

/**
 * 导出备份。
 *
 * 私密便签的密文信封默认不带走。它只靠 PIN 保护，而 unlock_secret 的冷却门只在本机
 * 生效 —— 备份文件一旦进了下载目录、网盘或聊天记录，猜 PIN 就不再受任何限制。
 * 所以只有在确实有已设 PIN 的私密便签时才多问一句，否则直接导出，不打扰用户。
 */
async function handleExportBackup() {
  closeMenus();
  if (!hasSealedSecret.value) {
    await runExport(false);
    return;
  }
  includeSecretsInExport.value = false;
  isExportConfirmOpen.value = true;
}

async function confirmExportBackup() {
  const includeSecrets = includeSecretsInExport.value;
  isExportConfirmOpen.value = false;
  await runExport(includeSecrets);
}

async function runExport(includeSecrets: boolean) {
  releaseExportUrl();

  const anchor = document.createElement('a');
  try {
    const json = await api.exportBackup(includeSecrets);
    const blob = new Blob([json], { type: 'application/json' });
    lastExportUrl = URL.createObjectURL(blob);
    anchor.href = lastExportUrl;
    // 文件名要用本地日期。toISOString() 是 UTC，UTC+8 凌晨导出会标成前一天。
    anchor.download = `zen_sticky_backup_${todayLocalDateStr()}.json`;
    anchor.style.display = 'none';
    document.body.appendChild(anchor);
    anchor.click();
    showToast(
      includeSecrets
        ? '备份已导出，其中含私密内容，请妥善保存。'
        : '备份已成功导出！（不含私密便签内容）'
    );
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
    // 贴边展开/收起每次移入移出都会触发，失败只记日志：这里弹 toast 会把提示区刷爆。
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
      // setTimeout 里抛出的异常连 unhandledrejection 的兜底都拿不到有用上下文，
      // 就地记日志。
      try {
        await api.setWindowDockState(dockSide.value, 'collapsed');
      } catch (err) {
        console.error('收起贴边窗口失败', err);
      }
    }
  }, delay);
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
    showToast('已关闭贴边自动隐藏');
  } else {
    showToast('已开启贴边自动隐藏');
    checkDockPosition();
  }
}

let mouseUpTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * 兜底：任何没被 catch 的异步失败都要露出来。
 *
 * applyState 覆盖了所有「调命令换状态」的处理器，但 watch 回调、防抖回调、以后新加
 * 的处理器都可能漏掉。Vue 不 await 事件处理器的返回值，漏掉的异常就只剩这一条事件；
 * 没有这个监听时它等于什么都没发生。
 */
function handleUnhandledRejection(e: PromiseRejectionEvent) {
  console.error('未处理的异步失败', e.reason);
  showToast('操作失败：' + errText(e.reason));
}

function handleWindowMouseUp() {
  // 句柄要存下来：窗口内任意一次点击都会排一个 300ms 的检查，
  // 卸载时若不清理就会在组件消失后继续跑。
  if (mouseUpTimer) clearTimeout(mouseUpTimer);
  mouseUpTimer = setTimeout(checkDockPosition, 300);
}

let unlistenMoved: (() => void) | null = null;
let unlistenResized: (() => void) | null = null;
let unlistenStateRefreshed: UnlistenFn | null = null;
let unlistenResetRequest: UnlistenFn | null = null;
let moveDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let initialDockTimer: ReturnType<typeof setTimeout> | null = null;
let geometrySaveTimer: ReturnType<typeof setTimeout> | null = null;

function scheduleGeometrySave() {
  if (geometrySaveTimer) clearTimeout(geometrySaveTimer);
  geometrySaveTimer = setTimeout(() => {
    geometrySaveTimer = null;
    void api.saveWindowGeometry().catch(err => console.warn('窗口几何保存失败:', err));
  }, 400);
}

onMounted(async () => {
  // 必须在 initData 之前注册：首帧的 get_initial_data 也要能带回待报的落盘失败。
  onSaveFailure(message => {
    showToast(`保存到磁盘失败，改动尚未落盘：${message}`);
  });

  initData();
  window.addEventListener('keydown', handleKeydown);
  window.addEventListener('unhandledrejection', handleUnhandledRejection);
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
        scheduleGeometrySave();
        if (moveDebounceTimer) clearTimeout(moveDebounceTimer);
        moveDebounceTimer = setTimeout(() => {
          checkDockPosition();
        }, 200);
      });
      unlistenResized = await win.onResized(() => scheduleGeometrySave());
    }
  } catch (e) {
    console.warn('onMoved listener failed:', e);
  }

  try {
    unlistenStateRefreshed = await listen<AppState>('state-refreshed', event => {
      if (event.payload) {
        const wasSecretUnlocked =
          currentCategory.value?.cat_type === 'secret' && currentCategory.value.is_unlocked;
        state.value = event.payload;
        const active = state.value.categories[state.value.active_index];
        if (wasSecretUnlocked && (!active || !active.is_unlocked)) {
          unlockedSecretText.value = '';
          secretError.value = '';
        }
        showToast('已同步最新状态');
      }
    });
  } catch (e) {
    console.warn('state-refreshed listener failed:', e);
  }

  try {
    unlistenResetRequest = await listen('tray-request-reset-seed', () => {
      isResetConfirmOpen.value = true;
    });
  } catch (e) {
    console.warn('tray-request-reset-seed listener failed:', e);
  }

  // 初始检测贴边
  initialDockTimer = setTimeout(checkDockPosition, 600);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  window.removeEventListener('unhandledrejection', handleUnhandledRejection);
  window.removeEventListener('mouseup', handleWindowMouseUp);
  window.removeEventListener('mouseup', handleSelectionChange);
  window.removeEventListener('keyup', handleSelectionChange);
  window.removeEventListener('focusin', handleFocusIn);
  window.removeEventListener('select', handleSelectionChange, true);
  window.removeEventListener('input', handleSelectionChange, true);
  document.removeEventListener('selectionchange', handleSelectionChange);
  if (unlistenMoved) unlistenMoved();
  if (unlistenResized) unlistenResized();
  if (unlistenStateRefreshed) unlistenStateRefreshed();
  if (unlistenResetRequest) unlistenResetRequest();
  if (collapseTimer) clearTimeout(collapseTimer);
  if (moveDebounceTimer) clearTimeout(moveDebounceTimer);
  if (geometrySaveTimer) clearTimeout(geometrySaveTimer);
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
  /* DOM 顺序是标签栏在前、便签主体在后；左侧停靠时将主体放到屏幕侧。 */
  flex-direction: row-reverse;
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

.btn-primary-confirm {
  background: #8b5cf6;
  color: #ffffff;
}

.btn-primary-confirm:hover {
  background: #7c3aed;
}

.export-option {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  padding: 8px 9px;
  margin: 2px 0 4px;
  border: 1px solid var(--border-color);
  border-radius: 6px;
  background: var(--bg-card);
  cursor: pointer;
}

.export-option input {
  margin-top: 1px;
  flex-shrink: 0;
  cursor: pointer;
}

.export-option-text {
  display: flex;
  flex-direction: column;
  gap: 3px;
  font-size: 10.5px;
  line-height: 1.5;
  color: var(--text-main);
}

.export-option-hint {
  color: var(--text-muted);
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
