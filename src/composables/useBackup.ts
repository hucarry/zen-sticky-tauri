import { ref, type ComputedRef, type Ref } from 'vue';
import { api } from '../api/tauri';
import { todayLocalDateStr } from '../lib/localdate';
import type { AppState } from '../types';

export interface BackupOptions {
  state: Ref<AppState>;
  hasSealedSecret: ComputedRef<boolean>;
  closeMenus: () => void;
  showToast: (message: string) => void;
}

export function useBackup(options: BackupOptions) {
  const isExportConfirmOpen = ref(false);
  /** 导出时是否一起带走私密便签的密文。每次都从"不带"开始，不记住上次的选择。 */
  const includeSecretsInExport = ref(false);
  const fileInputRef = ref<HTMLInputElement | null>(null);

  let lastExportUrl: string | null = null;

  function releaseExportUrl() {
    if (lastExportUrl) {
      URL.revokeObjectURL(lastExportUrl);
      lastExportUrl = null;
    }
  }

  async function runExport(includeSecrets: boolean) {
    releaseExportUrl();

    const anchor = document.createElement('a');
    try {
      const json = await api.exportBackup(includeSecrets);
      const blob = new Blob([json], { type: 'application/json' });
      lastExportUrl = URL.createObjectURL(blob);
      anchor.href = lastExportUrl;
      anchor.download = `zen_sticky_backup_${todayLocalDateStr()}.json`;
      anchor.style.display = 'none';
      document.body.appendChild(anchor);
      anchor.click();
      options.showToast(
        includeSecrets
          ? '备份已导出，其中含私密内容，请妥善保存。'
          : '备份已成功导出！（不含私密便签内容）'
      );
    } catch (err: unknown) {
      options.showToast(`导出失败: ${err}`);
    } finally {
      anchor.remove();
    }
  }

  async function handleExportBackup() {
    options.closeMenus();
    if (!options.hasSealedSecret.value) {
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

  function triggerImport() {
    options.closeMenus();
    fileInputRef.value?.click();
  }

  function handleImportFile(e: Event) {
    const target = e.target as HTMLInputElement;
    const file = target.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = async evt => {
      try {
        options.state.value = await api.importBackup(String(evt.target?.result));
        options.showToast('备份数据已成功恢复！');
      } catch (err: unknown) {
        options.showToast(`导入失败: ${err}`);
      }
    };
    reader.readAsText(file);
  }

  return {
    isExportConfirmOpen,
    includeSecretsInExport,
    fileInputRef,
    handleExportBackup,
    confirmExportBackup,
    triggerImport,
    handleImportFile,
    releaseExportUrl,
  };
}
