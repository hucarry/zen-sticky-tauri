<template>
  <section class="memo-panel">
    <!-- 格式工具栏 -->
    <div class="memo-toolbar">
      <div class="format-buttons">
        <button class="tool-btn" title="粗体 (Ctrl+B)" @click="applyFormat('bold')">
          <Bold :size="12" />
        </button>
        <button class="tool-btn" title="斜体 (Ctrl+I)" @click="applyFormat('italic')">
          <Italic :size="12" />
        </button>
        <button class="tool-btn" title="下划线 (Ctrl+U)" @click="applyFormat('underline')">
          <Underline :size="12" />
        </button>
        <button class="tool-btn" title="删除线" @click="applyFormat('strike')">
          <Strikethrough :size="12" />
        </button>
        <button class="tool-btn" title="标题" @click="applyFormat('heading')">
          <Heading :size="12" />
        </button>
        <button class="tool-btn" title="无序列表" @click="applyFormat('list')">
          <List :size="12" />
        </button>
        <button class="tool-btn" title="引用" @click="applyFormat('quote')">
          <Quote :size="12" />
        </button>
        <button class="tool-btn" title="代码块" @click="applyFormat('code')">
          <Code :size="12" />
        </button>
      </div>

      <button
        class="toggle-preview-btn"
        :class="{ active: isPreview }"
        @click="isPreview = !isPreview"
      >
        <component :is="isPreview ? Edit3 : Eye" :size="12" />
        <span>{{ isPreview ? '编辑' : '预览' }}</span>
      </button>
    </div>

    <!-- 编辑器与预览区域 -->
    <div class="memo-content-container">
      <textarea
        v-if="!isPreview"
        ref="textareaRef"
        v-model="localText"
        class="memo-textarea"
        placeholder="写下你的想法、备忘或 Markdown 笔记..."
        aria-label="备忘正文"
        @input="handleInput"
        @blur="handleBlur"
      ></textarea>

      <!--
        renderedHtml 来自 lib/markup.ts 的 renderMemoText：先转义 & < > 再套用标记，
        注入载荷有测试覆盖（src/lib/__tests__/markup.test.ts）。
      -->
      <!-- eslint-disable-next-line vue/no-v-html -->
      <div v-else class="memo-preview" v-html="renderedHtml"></div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, computed, watch, onUnmounted } from 'vue';
import {
  Bold,
  Italic,
  Underline,
  Strikethrough,
  Heading,
  List,
  Quote,
  Code,
  Eye,
  Edit3,
} from 'lucide-vue-next';
import { renderMemoText } from '../lib/markup';
import { debounce } from '../lib/debounce';

const props = defineProps<{
  memoText: string;
}>();

const emit = defineEmits<{
  (e: 'update-memo', text: string): void;
}>();

const localText = ref(props.memoText || '');
const isPreview = ref(false);
const textareaRef = ref<HTMLTextAreaElement | null>(null);

watch(
  () => props.memoText,
  newVal => {
    if (newVal !== localText.value) {
      localText.value = newVal || '';
    }
  }
);

function handleInput() {
  pushMemo(localText.value);
}

/**
 * 此前每次击键都 emit 一次，App 随即调 update_memo，后端把整棵状态树序列化并
 * 全量落盘、还顺带 copy 一次备份 —— 一次击键一次全盘写。
 * flush 在失焦与卸载时调用，否则最后一段输入会随定时器一起消失。
 */
const pushMemo = debounce((text: string) => emit('update-memo', text), 400);

function handleBlur() {
  pushMemo.flush();
}

onUnmounted(() => {
  pushMemo.flush();
});

function applyFormat(format: string) {
  const el = textareaRef.value;
  if (!el) return;

  const start = el.selectionStart;
  const end = el.selectionEnd;
  const val = el.value;
  const sel = val.substring(start, end);

  // 必须全部使用标记语法。正文现在会先转义再渲染（v-html 的注入防护），
  // 直接插入 <u></u> 只会显示成字面的 &lt;u&gt;。
  const tags: Record<string, [string, string]> = {
    bold: ['**', '**'],
    italic: ['*', '*'],
    underline: ['++', '++'],
    strike: ['~~', '~~'],
    heading: ['## ', ''],
    list: ['- ', ''],
    quote: ['> ', ''],
    code: ['`', '`'],
  };

  const [open, close] = tags[format] || ['', ''];
  localText.value = val.substring(0, start) + open + sel + close + val.substring(end);
  // 工具栏是一次明确的编辑动作，不必等防抖窗口
  pushMemo(localText.value);
  pushMemo.flush();

  requestAnimationFrame(() => {
    el.focus();
    el.setSelectionRange(start + open.length, end + open.length);
  });
}

const renderedHtml = computed(() => renderMemoText(localText.value));
</script>

<style scoped>
.memo-panel {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 8px 10px;
}

.memo-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 6px;
  padding-bottom: 4px;
  border-bottom: 1px solid var(--border-color);
}

.format-buttons {
  display: flex;
  gap: 2px;
}

.tool-btn {
  width: 22px;
  height: 22px;
  border: none;
  background: transparent;
  color: var(--text-muted);
  border-radius: 3px;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: all 0.12s ease;
}

.tool-btn:hover {
  background: var(--bg-hover);
  color: var(--text-main);
}

.toggle-preview-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 10.5px;
  font-weight: 600;
  border: 1px solid var(--border-color);
  background: var(--bg-card);
  color: var(--text-muted);
  border-radius: var(--radius-sm);
  padding: 2px 6px;
  cursor: pointer;
}

.toggle-preview-btn.active {
  background: var(--tab-accent);
  color: #ffffff;
}

.memo-content-container {
  flex: 1;
  display: flex;
  overflow: hidden;
}

.memo-textarea {
  width: 100%;
  height: 100%;
  border: none;
  background: transparent;
  color: var(--text-main);
  font-family: var(--font-sans);
  font-size: 12.5px;
  line-height: 1.6;
  resize: none;
  outline: none;
  user-select: text;
  -webkit-user-select: text;
}

.memo-preview {
  width: 100%;
  height: 100%;
  overflow-y: auto;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--text-main);
  user-select: text;
  -webkit-user-select: text;
}
</style>
