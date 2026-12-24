import { APP_VERSION, versionCodeOf } from '../lib/version';

export interface AetherNativeBridge {
  updateMetadata(metadataJson: string): void;
  updatePlaybackState(
    isPlaying: boolean,
    positionMs: number,
    durationMs: number,
    playbackSpeed: number
  ): void;
  setTransitioning?(transitioning: boolean): void;
  openBatteryOptimizationSettings?(): void;
  isIgnoringBatteryOptimizations?(): boolean;
  getServerBaseUrl(): string;
  getRemoteServerUrl(): string;
  setRemoteServerUrl(url: string): boolean;
  haptic(kind: 'tick' | 'select' | 'toggle' | 'heavy'): void;
  setSystemBarStyle(darkIcons: boolean): void;
  shareTrack(title: string, artist: string, url: string): void;
  saveFile?(requestId: string, fileName: string, mimeType: string, base64Data: string): boolean;
  getAppInfo(): string;
}

export type NativeSaveStatus = 'saved' | 'cancelled' | 'failed';

export interface NativeMetadataPayload {
  videoId: string;
  title: string;
  artist: string;
  album: string;
  artworkUrl: string | null;
  durationMs: number;
  positionMs: number;
  isPlaying: boolean;
  isLiked: boolean;
  canSkipPrev: boolean;
  canSkipNext: boolean;
}

export type AetherMediaAction =
  | { type: 'play' }
  | { type: 'pause' }
  | { type: 'toggle' }
  | { type: 'next' }
  | { type: 'previous' }
  | { type: 'stop' }
  | { type: 'seek'; positionMs: number }
  | { type: 'toggleLike' };

export interface NativeAppInfo {
  platform: 'android' | 'web';
  versionName: string;
  versionCode: number;
  localPort: number;
  remoteServerUrl: string;
}

declare global {
  interface Window {
    AetherNative?: AetherNativeBridge;
    __aetherMediaAction?: (action: AetherMediaAction) => void;
    __aetherAppVisibility?: (visible: boolean) => void;
    __aetherFileSaveResult?: (result: { requestId: string; status: NativeSaveStatus }) => void;
  }
}

type MediaActionListener = (action: AetherMediaAction) => void;
type VisibilityListener = (visible: boolean) => void;
const listeners = new Set<MediaActionListener>();
const visibilityListeners = new Set<VisibilityListener>();
const pendingSaves = new Map<string, (status: NativeSaveStatus) => void>();
let saveCounter = 0;
let nativeAppVisible = true;
let lastEmittedVisible = true;
let domVisibilityBound = false;

export function isAppVisible(): boolean {
  const domVisible = typeof document === 'undefined' || !document.hidden;
  return nativeAppVisible && domVisible;
}

function notifyVisibilityListeners() {
  const next = isAppVisible();
  if (next === lastEmittedVisible) return;
  lastEmittedVisible = next;
  for (const fn of visibilityListeners) {
    try {
      fn(next);
    } catch {
      // isolate listener errors
    }
  }
}

function ensureGlobalReceiver() {
  if (typeof window !== 'undefined') {
    window.__aetherMediaAction = (action: AetherMediaAction) => {
      for (const fn of listeners) {
        try {
          fn(action);
        } catch {
          // isolate listener errors
        }
      }
    };
    window.__aetherAppVisibility = (visible: boolean) => {
      nativeAppVisible = Boolean(visible);
      notifyVisibilityListeners();
    };
    window.__aetherFileSaveResult = ({ requestId, status }) => {
      const settle = pendingSaves.get(requestId);
      pendingSaves.delete(requestId);
      settle?.(status === 'saved' || status === 'cancelled' ? status : 'failed');
    };
  }
  if (!domVisibilityBound && typeof document !== 'undefined') {
    domVisibilityBound = true;
    document.addEventListener('visibilitychange', () => {
      notifyVisibilityListeners();
    });
  }
}
ensureGlobalReceiver();

export function isAndroidNative(): boolean {
  return typeof window !== 'undefined' && typeof window.AetherNative !== 'undefined';
}

export function subscribeNativeMediaActions(listener: MediaActionListener): () => void {
  ensureGlobalReceiver();
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function subscribeAppVisibility(listener: VisibilityListener): () => void {
  ensureGlobalReceiver();
  visibilityListeners.add(listener);
  return () => {
    visibilityListeners.delete(listener);
  };
}

export function getApiBaseUrl(): string {
  try {
    if (window.AetherNative) {
      const base = window.AetherNative.getServerBaseUrl();
      if (base && base.trim().length > 0) {
        return base.replace(/\/+$/, '');
      }
    }
  } catch {
    // fallback to same-origin
  }
  return '';
}

export function getAbsoluteOriginForBridge(): string {
  const base = getApiBaseUrl();
  if (base) return base;
  if (typeof window !== 'undefined') {
    return window.location.origin;
  }
  return 'http://127.0.0.1:8787';
}

export function getRemoteServerUrl(): string {
  try {
    if (window.AetherNative) {
      return window.AetherNative.getRemoteServerUrl() || '';
    }
  } catch {
    // ignore
  }
  return '';
}

export function setRemoteServerUrl(url: string): boolean {
  try {
    if (window.AetherNative) {
      return window.AetherNative.setRemoteServerUrl(url);
    }
  } catch {
    // ignore
  }
  return false;
}

export function getNativeAppInfo(): NativeAppInfo {
  try {
    if (window.AetherNative) {
      const raw = window.AetherNative.getAppInfo();
      const parsed = JSON.parse(raw);
      return {
        platform: 'android',
        versionName: String(parsed.versionName ?? APP_VERSION),
        versionCode: Number(parsed.versionCode ?? versionCodeOf(APP_VERSION)),
        localPort: Number(parsed.localPort ?? 0),
        remoteServerUrl: String(parsed.remoteServerUrl ?? ''),
      };
    }
  } catch {
    // ignore
  }
  return {
    platform: 'web',
    versionName: APP_VERSION,
    versionCode: versionCodeOf(APP_VERSION),
    localPort: 0,
    remoteServerUrl: '',
  };
}

export function triggerHaptic(kind: 'tick' | 'select' | 'toggle' | 'heavy' = 'tick') {
  try {
    if (window.AetherNative) {
      window.AetherNative.haptic(kind);
      return;
    }
    if (typeof navigator !== 'undefined' && 'vibrate' in navigator) {
      const ms = kind === 'heavy' ? 18 : kind === 'toggle' ? 10 : 6;
      navigator.vibrate(ms);
    }
  } catch {
    // ignore
  }
}

export function setNativeSystemBarStyle(darkIcons: boolean) {
  try {
    window.AetherNative?.setSystemBarStyle(darkIcons);
  } catch {
    // ignore
  }
}

export function pushNativeMetadata(payload: NativeMetadataPayload) {
  try {
    window.AetherNative?.updateMetadata(JSON.stringify(payload));
  } catch {
    // ignore
  }
}

export function pushNativePlaybackState(
  isPlaying: boolean,
  positionMs: number,
  durationMs: number,
  playbackSpeed: number
) {
  try {
    window.AetherNative?.updatePlaybackState(
      isPlaying,
      Math.max(0, Math.round(positionMs)),
      Math.max(0, Math.round(durationMs)),
      playbackSpeed
    );
  } catch {
    // ignore
  }
}

export function setNativeTransitioning(transitioning: boolean) {
  try {
    window.AetherNative?.setTransitioning?.(Boolean(transitioning));
  } catch {
    // ignore
  }
}

export function openNativeBatterySettings(): boolean {
  try {
    if (window.AetherNative?.openBatteryOptimizationSettings) {
      window.AetherNative.openBatteryOptimizationSettings();
      return true;
    }
  } catch {
    // ignore
  }
  return false;
}

export function isNativeBatteryUnrestricted(): boolean | null {
  try {
    if (window.AetherNative?.isIgnoringBatteryOptimizations) {
      return Boolean(window.AetherNative.isIgnoringBatteryOptimizations());
    }
  } catch {
    // ignore
  }
  return null;
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(',', 2)[1] ?? '');
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/**
 * Asks the app to save a file where the user chooses (the WebView drops `<a download>` clicks).
 * Resolves 'saved' only after the app has written the file.
 */
export async function saveNativeFile(blob: Blob, fileName: string): Promise<NativeSaveStatus> {
  // The timestamp keeps a late answer to a page that was reloaded from settling a new request.
  const requestId = `${Date.now()}-${++saveCounter}`;
  try {
    const base64 = await blobToBase64(blob);
    return await new Promise<NativeSaveStatus>((resolve) => {
      pendingSaves.set(requestId, resolve);
      if (!window.AetherNative?.saveFile?.(requestId, fileName, blob.type, base64)) resolve('failed');
    });
  } catch {
    return 'failed';
  } finally {
    pendingSaves.delete(requestId);
  }
}

export async function shareNativeOrWeb(title: string, artist: string, url: string): Promise<boolean> {
  try {
    if (window.AetherNative) {
      window.AetherNative.shareTrack(title, artist, url);
      return true;
    }
    if (typeof navigator !== 'undefined' && navigator.share) {
      await navigator.share({
        title: `${title} — ${artist}`,
        text: `Listen to ${title} by ${artist} on Rinoto`,
        url,
      });
      return true;
    }
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      await navigator.clipboard.writeText(`${title} — ${artist}\n${url}`);
      return true;
    }
  } catch {
    // cancelled or unavailable
  }
  return false;
}
