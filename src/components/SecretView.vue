<template>
  <section class="secret-panel">
    <!-- 锁屏状态 -->
    <div v-if="!isUnlocked" class="lock-screen">
      <div class="lock-icon-box">
        <Lock :size="32" class="lock-icon" />
      </div>
      <h3 class="lock-title">私密便签保护</h3>
      <p class="lock-desc">内容受 Argon2id + XChaCha20 硬件级加密保护</p>

      <div class="pin-input-group">
        <input
          v-model="pin"
          type="password"
          placeholder="请输入解锁 PIN 码..."
          class="pin-input"
          @keydown.enter="handleUnlock"
        />
        <button class="unlock-btn" @click="handleUnlock">
          <KeyRound :size="14" />
          <span>解锁</span>
        </button>
      </div>

      <div v-if="errorMsg" class="error-msg">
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
        v-model="plainText"
        class="secret-textarea"
        placeholder="在这里输入受端到端加密保护的私密内容..."
        @input="handleTextInput"
      ></textarea>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, watch } from 'vue';
import { Lock, Unlock, KeyRound } from 'lucide-vue-next';

const props = defineProps<{
  isUnlocked: boolean;
  unlockedText?: string;
  errorMsg?: string;
}>();

const emit = defineEmits<{
  (e: 'unlock', pin: string): void;
  (e: 'lock-now'): void;
  (e: 'update-secret-text', text: string): void;
}>();

const pin = ref('');
const plainText = ref(props.unlockedText || '');

watch(
  () => props.unlockedText,
  (newVal) => {
    plainText.value = newVal || '';
  }
);

watch(
  () => props.isUnlocked,
  (val) => {
    if (!val) {
      pin.value = '';
    }
  }
);

function handleUnlock() {
  if (pin.value.trim()) {
    emit('unlock', pin.value.trim());
  }
}

function handleTextInput() {
  emit('update-secret-text', plainText.value);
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
  width: 52px;
  height: 52px;
  border-radius: var(--radius-pill);
  background: var(--bg-hover);
  display: flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 4px;
}

.lock-icon {
  color: var(--accent-rose);
}

.lock-title {
  font-size: 13px;
  font-weight: 700;
}

.lock-desc {
  font-size: 11px;
  color: var(--text-muted);
  max-width: 200px;
  line-height: 1.35;
}

.pin-input-group {
  display: flex;
  gap: 6px;
  margin-top: 6px;
  width: 100%;
  max-width: 220px;
}

.pin-input {
  flex: 1;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-sm);
  background: var(--bg-card);
  color: var(--text-main);
  outline: none;
  font-size: 12px;
  user-select: text;
  -webkit-user-select: text;
}

.pin-input:focus {
  border-color: var(--accent-rose);
}

.unlock-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 0 10px;
  border-radius: var(--radius-sm);
  border: none;
  background: var(--accent-rose);
  color: #ffffff;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
}

.error-msg {
  color: var(--accent-rose);
  font-size: 11px;
  margin-top: 4px;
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
