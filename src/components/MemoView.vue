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
        @input="handleInput"
      ></textarea>

      <div
        v-else
        class="memo-preview"
        v-html="renderedHtml"
      ></div>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, computed, watch } from 'vue';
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
  (newVal) => {
    if (newVal !== localText.value) {
      localText.value = newVal || '';
    }
  }
);

function handleInput() {
  emit('update-memo', localText.value);
}

function applyFormat(format: string) {
  const el = textareaRef.value;
  if (!el) return;

  const start = el.selectionStart;
  const end = el.selectionEnd;
  const val = el.value;
  const sel = val.substring(start, end);

  const tags: Record<string, [string, string]> = {
    bold: ['**', '**'],
    italic: ['*', '*'],
    underline: ['<u>', '</u>'],
    strike: ['~~', '~~'],
    heading: ['## ', ''],
    list: ['- ', ''],
    quote: ['> ', ''],
    code: ['`', '`'],
  };

  const [open, close] = tags[format] || ['', ''];
  localText.value = val.substring(0, start) + open + sel + close + val.substring(end);
  emit('update-memo', localText.value);

  setTimeout(() => {
    el.focus();
    el.setSelectionRange(start + open.length, end + open.length);
  }, 0);
}

// 先转义再注入标记，否则 v-html 会执行正文里的任意 HTML。
// 顺序很关键：& 必须最先替换，否则会二次转义后续生成的实体。
function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

const renderedHtml = computed(() => {
  const raw = escapeHtml(localText.value || '');
  return raw
    .replace(/^### (.*$)/gim, '<h3>$1</h3>')
    .replace(/^## (.*$)/gim, '<h2>$1</h2>')
    .replace(/^# (.*$)/gim, '<h1>$1</h1>')
    .replace(/^> (.*$)/gim, '<blockquote>$1</blockquote>')
    .replace(/\*\*(.+?)\*\*/g, '<b>$1</b>')
    .replace(/~~(.+?)~~/g, '<s>$1</s>')
    .replace(/\*(.+?)\*/g, '<i>$1</i>')
    .replace(/\n/gim, '<br />');
});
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
