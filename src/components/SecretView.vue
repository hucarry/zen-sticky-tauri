<template>
  <section class="secret-panel">
    <!-- 首次设置 PIN：secret 信封还不存在，此前这个状态被误当成"已加密的锁屏" -->
    <div v-if="!hasPin" class="lock-screen">
      <div class="lock-icon-box">
        <ShieldCheck :size="32" class="lock-icon" />
      </div>
      <h3 class="lock-title">设置私密便签 PIN</h3>
      <p class="lock-desc">首次使用需设定一个 PIN，之后内容仅能凭此 PIN 打开</p>

      <div class="pin-setup-group">
        <input
          ref="newPinInputRef"
          v-model="newPin"
          type="password"
          :placeholder="`设置 PIN 码（至少 ${MIN_PIN_LEN} 位）`"
          class="pin-input"
          aria-label="设置 PIN 码"
          @keydown.enter="handleSetup"
        />
        <input
          v-model="confirmPin"
          type="password"
          placeholder="再次输入以确认"
          class="pin-input"
          aria-label="确认 PIN 码"
          @keydown.enter="handleSetup"
        />
        <button class="unlock-btn setup-btn" @click="handleSetup">
          <ShieldCheck :size="14" aria-hidden="true" />
          <span>启用加密</span>
        </button>
      </div>

      <p class="pin-warning">PIN 不会被保存在任何地方，遗失后内容无法恢复。</p>

      <div v-if="setupError || errorMsg" class="error-msg" role="alert">
        {{ setupError || errorMsg }}
      </div>
    </div>

    <!-- 锁屏状态 -->
    <div v-else-if="!isUnlocked" class="lock-screen">
      <div class="lock-icon-box">
        <Lock :size="32" class="lock-icon" />
      </div>
      <h3 class="lock-title">私密便签保护</h3>
      <p class="lock-desc">内容受 Argon2id + XChaCha20 硬件级加密保护</p>

      <div class="pin-input-group">
        <input
          ref="pinInputRef"
          v-model="pin"
          type="password"
          placeholder="输入 PIN 码自动解锁..."
          class="pin-input"
          aria-label="解锁 PIN 码"
          autofocus
          @input="handlePinInput"
          @keydown.enter="handleUnlock"
        />
      </div>

      <div v-if="errorMsg" class="error-msg" role="alert">
        {{ errorMsg }}
      </div>
    </div>

    <!-- 解锁状态 -->
    <div v-else class="unlocked-screen">
      <div class="unlocked-header">
        <div class="unlocked-badge">
          <Unlock :size="12" />
          <span>已安全解锁</span>
        </div>
        <button class="lock-now-btn" title="立即上锁" @click="$emit('lock-now')">
          <Lock :size="12" />
          <span>锁定</span>
        </button>
      </div>

      <textarea
        ref="secretTextareaRef"
        v-model="plainText"
        class="secret-textarea"
        placeholder="在这里输入受端到端加密保护的私密内容..."
        aria-label="私密正文"
        @input="handleTextInput"
        @blur="handleTextBlur"
      ></textarea>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, watch, onMounted, onUnmounted, nextTick } from 'vue';
import { Lock, Unlock, ShieldCheck } from 'lucide-vue-next';
import { debounce } from '../lib/debounce';

/// 与后端 crypto::MIN_PIN_LEN 保持一致；后端仍会独立校验，这里只是即时反馈。
const MIN_PIN_LEN = 6;

const props = defineProps<{
  isUnlocked: boolean;
  hasPin: boolean;
  unlockedText?: string;
  errorMsg?: string;
}>();

const emit = defineEmits<{
  (e: 'unlock', pin: string): void;
  (e: 'setup-pin', pin: string): void;
  (e: 'lock-now'): void;
  (e: 'update-secret-text', text: string): void;
}>();

const pin = ref('');
const newPin = ref('');
const confirmPin = ref('');
const setupError = ref('');
const plainText = ref(props.unlockedText || '');

const pinInputRef = ref<HTMLInputElement | null>(null);
const newPinInputRef = ref<HTMLInputElement | null>(null);
const secretTextareaRef = ref<HTMLTextAreaElement | null>(null);

function focusAppropriateInput() {
  nextTick(() => {
    if (!props.hasPin) {
      newPinInputRef.value?.focus();
    } else if (!props.isUnlocked) {
      pinInputRef.value?.focus();
    } else {
      secretTextareaRef.value?.focus();
    }
  });
}

onMounted(() => {
  focusAppropriateInput();
});

watch(
  () => props.unlockedText,
  newVal => {
    plainText.value = newVal || '';
  }
);

watch(
  () => props.isUnlocked,
  val => {
    if (!val) {
      pin.value = '';
    }
    focusAppropriateInput();
  }
);

watch(
  () => props.hasPin,
  () => {
    newPin.value = '';
    confirmPin.value = '';
    setupError.value = '';
    focusAppropriateInput();
  }
);

const autoUnlockDebounced = debounce((p: string) => {
  if (p.length >= MIN_PIN_LEN && !props.isUnlocked) {
    emit('unlock', p);
  }
}, 80);

function handlePinInput() {
  const trimmed = pin.value.trim();
  if (trimmed.length >= MIN_PIN_LEN) {
    autoUnlockDebounced(trimmed);
  }
}

function handleUnlock() {
  const trimmed = pin.value.trim();
  if (trimmed) {
    autoUnlockDebounced.cancel();
    emit('unlock', trimmed);
  }
}

/**
 * 每次 emit 都会让后端跑一整轮 Argon2id（m=19MiB）重新封装并落盘，而且全程
 * 持着全局 mutex。此前是 @input 逐字符触发 —— 每敲一个键 19MB 分配加数十毫秒
 * KDF，输入私密内容会明显卡顿。这里的等待时间比普通备忘更长一些。
 * flush 在失焦与卸载时调用，否则最后一段输入不会被加密保存。
 */
const pushSecretText = debounce((text: string) => emit('update-secret-text', text), 600);

function handleTextInput() {
  pushSecretText(plainText.value);
}

function handleTextBlur() {
  pushSecretText.flush();
}

onUnmounted(() => {
  autoUnlockDebounced.cancel();
  pushSecretText.flush();
});

function handleSetup() {
  const candidate = newPin.value.trim();
  if (candidate.length < MIN_PIN_LEN) {
    setupError.value = `PIN 至少需要 ${MIN_PIN_LEN} 位`;
    return;
  }
  if (candidate !== confirmPin.value.trim()) {
    setupError.value = '两次输入的 PIN 不一致';
    return;
  }
  setupError.value = '';
  emit('setup-pin', candidate);
}
</script>

<style scoped>
.secret-panel {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 12px;
}

.lock-screen {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  gap: 8px;
}

.lock-icon-box {
  width: 58px;
  height: 58px;
  border-radius: 50%;
  background: rgba(244, 63, 94, 0.08);
  border: 1px solid rgba(244, 63, 94, 0.14);
  display: flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 6px;
}

.lock-icon {
  color: var(--accent-rose);
}

.lock-title {
  font-size: 13.5px;
  font-weight: 700;
  color: var(--text-main);
}

.lock-desc {
  font-size: 11px;
  color: var(--text-muted);
  max-width: 220px;
  line-height: 1.4;
}

.pin-input-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 8px;
  width: 100%;
  max-width: 190px;
}

/* 首次设置需要两栏输入 + 一个按钮，纵向堆叠 */
.pin-setup-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 8px;
  width: 100%;
  max-width: 190px;
}

.setup-btn {
  width: 100%;
  height: 32px;
  justify-content: center;
  border-radius: 8px;
  background: linear-gradient(135deg, #10b981 0%, #059669 100%);
  box-shadow: 0 2px 8px rgba(16, 185, 129, 0.28);
}

.setup-btn:hover {
  background: linear-gradient(135deg, #34d399 0%, #059669 100%);
  box-shadow: 0 4px 12px rgba(16, 185, 129, 0.38);
  transform: translateY(-1px);
}

.pin-warning {
  margin-top: 8px;
  max-width: 200px;
  font-size: 10px;
  line-height: 1.4;
  text-align: center;
  color: var(--text-muted);
}

.pin-input {
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--border-color);
  border-radius: 8px;
  background: var(--bg-card);
  color: var(--text-main);
  outline: none;
  font-size: 12.5px;
  text-align: center;
  letter-spacing: 2px;
  user-select: text;
  -webkit-user-select: text;
  transition: all 0.15s ease;
}

.pin-input:focus {
  border-color: var(--accent-rose);
  box-shadow: 0 0 0 3px rgba(244, 63, 94, 0.14);
}

.unlock-btn {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 32px;
  padding: 0 14px;
  border-radius: 8px;
  border: none;
  background: linear-gradient(135deg, #f43f5e 0%, #e11d48 100%);
  color: #ffffff;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  box-shadow: 0 2px 8px rgba(244, 63, 94, 0.28);
  transition: all 0.15s cubic-bezier(0.16, 1, 0.3, 1);
}

.unlock-btn:hover {
  background: linear-gradient(135deg, #fb7185 0%, #e11d48 100%);
  box-shadow: 0 4px 12px rgba(244, 63, 94, 0.38);
  transform: translateY(-1px);
}

.unlock-btn:active {
  transform: translateY(0);
  box-shadow: 0 1px 4px rgba(244, 63, 94, 0.2);
}

.error-msg {
  color: #e11d48;
  background: rgba(244, 63, 94, 0.08);
  border: 1px solid rgba(244, 63, 94, 0.16);
  padding: 4px 12px;
  border-radius: 6px;
  font-size: 11px;
  font-weight: 500;
  margin-top: 6px;
  animation: shake 0.35s cubic-bezier(0.36, 0.07, 0.19, 0.97) both;
}

@keyframes shake {
  10%,
  90% {
    transform: translate3d(-1px, 0, 0);
  }
  20%,
  80% {
    transform: translate3d(2px, 0, 0);
  }
  30%,
  50%,
  70% {
    transform: translate3d(-3px, 0, 0);
  }
  40%,
  60% {
    transform: translate3d(3px, 0, 0);
  }
}

.unlocked-screen {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.unlocked-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
  padding-bottom: 4px;
  border-bottom: 1px solid var(--border-color);
}

.unlocked-badge {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  font-weight: 600;
  color: var(--accent-emerald);
}

.lock-now-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  border: 1px solid var(--border-color);
  background: var(--bg-card);
  color: var(--text-muted);
  font-size: 10.5px;
  padding: 2px 6px;
  border-radius: var(--radius-sm);
  cursor: pointer;
}

.secret-textarea {
  flex: 1;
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
</style>
