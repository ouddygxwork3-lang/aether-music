export interface AetherNativeBridge {
  updateMetadata(metadataJson: string): void;
  updatePlaybackState(
    isPlaying: boolean,
    positionMs: number,
    durationMs: number,
    playbackSpeed: number
  ): void;
  getServerBaseUrl(): string;
  getRemoteServerUrl(): string;
  setRemoteServerUrl(url: string): boolean;
  haptic(kind: 'tick' | 'select' | 'toggle' | 'heavy'): void;
  setSystemBarStyle(darkIcons: boolean): void;
  shareTrack(title: string, artist: string, url: string): void;
  getAppInfo(): string;
}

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
  }
}

type MediaActionListener = (action: AetherMediaAction) => void;
const listeners = new Set<MediaActionListener>();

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
        versionName: String(parsed.versionName ?? '1.0.0'),
        versionCode: Number(parsed.versionCode ?? 1),
        localPort: Number(parsed.localPort ?? 0),
        remoteServerUrl: String(parsed.remoteServerUrl ?? ''),
      };
    }
  } catch {
    // ignore
  }
  return {
    platform: 'web',
    versionName: '1.0.0',
    versionCode: 1,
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

export async function shareNativeOrWeb(title: string, artist: string, url: string): Promise<boolean> {
  try {
    if (window.AetherNative) {
      window.AetherNative.shareTrack(title, artist, url);
      return true;
    }
    if (typeof navigator !== 'undefined' && navigator.share) {
      await navigator.share({
        title: `${title} — ${artist}`,
        text: `Listen to ${title} by ${artist} on Aether`,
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
