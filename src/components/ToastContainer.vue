<template>
  <div class="toast-container">
    <div v-for="toast in toasts" :key="toast.id" class="toast">
      <span>{{ toast.message }}</span>
      <button v-if="toast.onUndo" class="toast-btn" @click="toast.onUndo">
        撤销
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
export interface ToastItem {
  id: string;
  message: string;
  onUndo?: () => void;
}

defineProps<{
  toasts: ToastItem[];
}>();
</script>

<style scoped>
.toast-container {
  position: absolute;
  bottom: 24px;
  left: 12px;
  right: 12px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  pointer-events: none;
  z-index: 100;
}

.toast {
  pointer-events: auto;
  background: var(--text-main);
  color: var(--bg-app);
  font-size: 11px;
  padding: 6px 10px;
  border-radius: var(--radius-sm);
  display: flex;
  align-items: center;
  justify-content: space-between;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.2);
  animation: slide-up 0.2s cubic-bezier(0.16, 1, 0.3, 1);
}

.toast-btn {
  background: transparent;
  border: 1px solid var(--bg-app);
  color: var(--bg-app);
  border-radius: 3px;
  font-size: 10px;
  padding: 1px 5px;
  cursor: pointer;
}

@keyframes slide-up {
  from {
    opacity: 0;
    transform: translateY(10px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>
