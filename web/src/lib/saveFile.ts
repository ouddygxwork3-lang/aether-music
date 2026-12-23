import { isAndroidNative, saveNativeFile, type NativeSaveStatus } from '../bridge/android';
import type { TranslationKey } from '../i18n';

type Notify = (key: TranslationKey, tone: 'default' | 'success' | 'error') => void;

const NATIVE_MESSAGES: Record<NativeSaveStatus, Parameters<Notify>> = {
  saved: ['file.saved', 'success'],
  cancelled: ['file.cancelled', 'default'],
  failed: ['file.failed', 'error'],
};

/**
 * Saves a file and tells the user the outcome. The Android app reports what really happened; a
 * browser takes over the download and reports nothing back, so there `browserKey` is shown.
 */
export async function saveFile(
  blob: Blob,
  fileName: string,
  browserKey: TranslationKey,
  notify: Notify
): Promise<void> {
  if (isAndroidNative()) {
    notify(...NATIVE_MESSAGES[await saveNativeFile(blob, fileName)]);
    return;
  }
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = fileName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1500);
  notify(browserKey, 'success');
}
