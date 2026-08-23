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
          :placeholder="`设置 PIN 码（至少 ${MIN_PIN_LEN} 位，可用纯数字）`"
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
/// 4 位纯数字是允许的，那边的注释写了为什么，以及代价由哪两道防线兜着。
const MIN_PIN_LEN = 4;

const props = defineProps<{
  catId: string;
  isUnlocked: boolean;
  hasPin: boolean;
  unlockedText?: string;
  errorMsg?: string;
}>();

const emit = defineEmits<{
  (e: 'unlock', pin: string): void;
  (e: 'setup-pin', pin: string): void;
  (e: 'lock-now'): void;
  (e: 'update-secret-text', catId: string, text: string): void;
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
      lastAttempt = '';
      plainText.value = '';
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

/**
 * 上一次已经发出去的候选 PIN。
 *
 * 每次 emit 都会让后端跑一整轮 Argon2id，而且失败会计入冷却。同一个字符串重复送
 * （自动解锁刚试过、用户又按了回车；或者退格再打回原样）除了白等一轮 KDF、白吃一次
 * 失败计数之外没有任何新信息。
 */
let lastAttempt = '';

/**
 * 自动解锁的等待时间。
 *
 * 此前是 80ms：输一个 8 位 PIN 会在长度 6、7、8 上各发一次尝试，也就是三轮
 * Argon2id、三次失败计数。等到用户手停下来再试一次就够了。
 *
 * 门槛降到 4 位之后这里又加长了一截。长度不再能说明"打完了"，一个 6 位 PIN 打到第
 * 4 位时就已经够格发一次尝试；只有"手停下来"这个信号还站得住，那就把它要求得更明确
 * 一些。打字中途的停顿通常在 200ms 上下，400ms 能滤掉绝大多数前缀尝试，而用户打完
 * 之后本来就要停手，多等这一下感觉不出来。
 */
const autoUnlockDebounced = debounce((p: string) => {
  if (p.length >= MIN_PIN_LEN && !props.isUnlocked && p !== lastAttempt) {
    lastAttempt = p;
    emit('unlock', p);
  }
}, 400);

function handlePinInput() {
  const trimmed = pin.value.trim();
  if (trimmed.length >= MIN_PIN_LEN) {
    autoUnlockDebounced(trimmed);
  }
}

function handleUnlock() {
  const trimmed = pin.value.trim();
  // 回车是明确的重试意图：即使刚自动试过同一串，也放它过去 —— 冷却结束后用户
  // 只能靠这条路重来。
  if (trimmed) {
    autoUnlockDebounced.cancel();
    lastAttempt = trimmed;
    emit('unlock', trimmed);
  }
}

/**
 * 每次 emit 都会让后端跑一整轮 Argon2id（m=19MiB）重新封装并落盘，而且全程
 * 持着全局 mutex。此前是 @input 逐字符触发 —— 每敲一个键 19MB 分配加数十毫秒
 * KDF，输入私密内容会明显卡顿。这里的等待时间比普通备忘更长一些。
 * flush 在失焦与卸载时调用，否则最后一段输入不会被加密保存。
 */
const pushSecretText = debounce(
  (catId: string, text: string) => emit('update-secret-text', catId, text),
  600
);

function handleTextInput() {
  // 600ms 是四条防抖里最长的一条，落地时切走的概率也最大：id 必须在击键时就锁定，
  // 否则这段正文会被封进另一条私密便签的信封 —— 只有对方的 PIN 才打得开。
  pushSecretText(props.catId, plainText.value);
}

function handleTextBlur() {
  pushSecretText.flush();
}

onUnmounted(() => {
  autoUnlockDebounced.cancel();
  pushSecretText.flush();
});

/** 切换便签之前由 App 调用：趁这条还解锁着，把欠下的那次加密写入交出去。 */
defineExpose({ flushPending: () => pushSecretText.flush() });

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
