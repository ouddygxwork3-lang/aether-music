import { isAndroidNative, saveNativeFile, type NativeSaveStatus } from '../bridge/android';
import type { TranslationKey } from '../i18n';

type Notify = (key: TranslationKey, tone: 'default' | 'success' | 'error') => void;

const NATIVE_MESSAGES: Record<NativeSaveStatus, Parameters<Notify>> = {
  saved: ['file.saved', 'success'],
  cancelled: ['file.cancelled', 'default'],
  failed: ['file.failed', 'error'],
};

/** Saves a file through the Android app and tells the user what really happened. */
export async function saveInApp(blob: Blob, fileName: string, notify: Notify): Promise<void> {
  notify(...NATIVE_MESSAGES[await saveNativeFile(blob, fileName)]);
}

/**
 * Saves a file and tells the user the outcome. A browser takes over the download and reports
 * nothing back, so there `browserKey` is shown.
 */
export async function saveFile(
  blob: Blob,
  fileName: string,
  browserKey: TranslationKey,
  notify: Notify
): Promise<void> {
  if (isAndroidNative()) return saveInApp(blob, fileName, notify);
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = fileName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1500);
  notify(browserKey, 'success');
}
