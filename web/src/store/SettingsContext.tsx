import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api/client';
import { audioEngine } from '../audio/engine';
import { setNativeSystemBarStyle } from '../bridge/android';
import { translate, type TranslationKey } from '../i18n';
import { initWasmDsp, isWasmLoaded } from '../lib/wasmDsp';
import type { AccentKey, AppSettings, HealthResponse } from '../types/api';

const STORAGE_KEY = 'aether.settings.v1';

export const DEFAULT_SETTINGS: AppSettings = {
  theme: 'dark',
  accent: 'celadon',
  language: 'th',
  eqEnabled: false,
  eqMode: 'manual',
  eqPreset: 'flat',
  eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  eqToneX: 0,
  eqToneY: 0,
  eqFocused: false,
  eqBalance: 0,
  eqLimiterEnabled: true,
  playbackSpeed: 1,
  crossfadeSeconds: 0,
  audioQuality: 'auto',
  liquidGlass: true,
  reduceMotion: false,
  lyricsTranslationLang: 'th',
};

export const ACCENT_PRESETS: Array<{ key: AccentKey; darkHex: string; lightHex: string }> = [
  { key: 'celadon', darkHex: '#0EE0C2', lightHex: '#007D6B' },
  { key: 'crimson', darkHex: '#FA243C', lightHex: '#FA243C' },
  { key: 'amber', darkHex: '#FF9F0A', lightHex: '#FF9500' },
  { key: 'emerald', darkHex: '#30D158', lightHex: '#34C759' },
  { key: 'cyan', darkHex: '#40C8E0', lightHex: '#30B0C7' },
  { key: 'azure', darkHex: '#0A84FF', lightHex: '#007AFF' },
  { key: 'indigo', darkHex: '#5E5CE6', lightHex: '#5856D6' },
  { key: 'violet', darkHex: '#BF5AF2', lightHex: '#AF52DE' },
  { key: 'rose', darkHex: '#FF375F', lightHex: '#FF2D55' },
];

interface BeforeInstallPromptEvent extends Event {
  prompt: () => Promise<void>;
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
}

interface SettingsContextValue {
  settings: AppSettings;
  resolvedTheme: 'dark' | 'light';
  limiterEnabled: boolean;
  setLimiterEnabled: (v: boolean) => void;
  updateSettings: (patch: Partial<AppSettings>, immediate?: boolean) => void;
  t: (key: TranslationKey) => string;
  wasmReady: boolean;
  health: HealthResponse | null;
  serverOnline: boolean;
  refreshHealth: () => Promise<void>;
  canInstallPwa: boolean;
  triggerPwaInstall: () => Promise<boolean>;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

function loadCachedSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_SETTINGS;
    const parsed = JSON.parse(raw) as Partial<AppSettings>;
    return {
      ...DEFAULT_SETTINGS,
      ...parsed,
      eqBands:
        Array.isArray(parsed.eqBands) && parsed.eqBands.length === 10
          ? parsed.eqBands
          : DEFAULT_SETTINGS.eqBands,
    };
  } catch {
    return DEFAULT_SETTINGS;
  }
}

export const SettingsProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [settings, setSettings] = useState<AppSettings>(loadCachedSettings);
  const [systemDark, setSystemDark] = useState<boolean>(() =>
    typeof window !== 'undefined'
      ? window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? true
      : true
  );
  const [wasmReady, setWasmReady] = useState<boolean>(isWasmLoaded());
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [serverOnline, setServerOnline] = useState<boolean>(false);
  const [deferredPrompt, setDeferredPrompt] = useState<BeforeInstallPromptEvent | null>(null);

  const saveTimerRef = useRef<number | null>(null);
  const pendingPatchRef = useRef<Partial<AppSettings>>({});

  const limiterEnabled = settings.eqLimiterEnabled;
  const resolvedTheme: 'dark' | 'light' =
    settings.theme === 'system' ? (systemDark ? 'dark' : 'light') : settings.theme;

  // Watch system color scheme
  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-color-scheme: dark)');
    if (!mq) return;
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  // Capture PWA install prompt
  useEffect(() => {
    const handler = (e: Event) => {
      e.preventDefault();
      setDeferredPrompt(e as BeforeInstallPromptEvent);
    };
    window.addEventListener('beforeinstallprompt', handler);
    return () => window.removeEventListener('beforeinstallprompt', handler);
  }, []);

  // Initialize WASM DSP asynchronously
  useEffect(() => {
    void initWasmDsp().then((loaded) => setWasmReady(loaded));
  }, []);

  // Load settings & health from backend
  const refreshHealth = useCallback(async () => {
    try {
      const h = await api.health();
      setHealth(h);
      setServerOnline(true);
    } catch {
      setServerOnline(false);
    }
  }, []);

  useEffect(() => {
    void refreshHealth();
    void api
      .getSettings()
      .then((remote) => {
        const merged: AppSettings = {
          ...DEFAULT_SETTINGS,
          ...remote,
          eqBands:
            Array.isArray(remote.eqBands) && remote.eqBands.length === 10
              ? remote.eqBands
              : DEFAULT_SETTINGS.eqBands,
        };
        setSettings(merged);
        try {
          localStorage.setItem(STORAGE_KEY, JSON.stringify(merged));
        } catch {
          // ignore
        }
      })
      .catch(() => {
        // stay on local cache when server is not running
      });
  }, [refreshHealth]);

  // Apply DOM tokens & native status bar styling
  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute('data-theme', resolvedTheme);
    root.setAttribute('data-accent', settings.accent);
    root.setAttribute('data-glass', settings.liquidGlass ? 'on' : 'off');
    root.setAttribute('data-reduce-motion', settings.reduceMotion ? 'true' : 'false');
    root.setAttribute('lang', settings.language);

    const metaTheme = document.querySelector('meta[name="theme-color"]');
    if (metaTheme) {
      metaTheme.setAttribute('content', resolvedTheme === 'dark' ? '#061416' : '#FFFFFF');
    }
    setNativeSystemBarStyle(resolvedTheme === 'light');
  }, [resolvedTheme, settings.accent, settings.liquidGlass, settings.reduceMotion, settings.language]);

  // Sync audio engine parameters
  useEffect(() => {
    audioEngine.updateEq({
      enabled: settings.eqEnabled,
      bands: settings.eqBands,
      balance: settings.eqBalance,
      limiterEnabled,
    });
    audioEngine.setCrossfadeSeconds(settings.crossfadeSeconds);
    audioEngine.setPlaybackRate(settings.playbackSpeed);
  }, [
    settings.eqEnabled,
    settings.eqBands,
    settings.eqBalance,
    settings.crossfadeSeconds,
    settings.playbackSpeed,
    limiterEnabled,
  ]);

  const flushSettings = useCallback((patch: Partial<AppSettings>) => {
    void api.updateSettings(patch).catch(() => undefined);
  }, []);

  const updateSettings = useCallback(
    (patch: Partial<AppSettings>, immediate = false) => {
      setSettings((prev) => {
        const next = { ...prev, ...patch };
        try {
          localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
        } catch {
          // ignore
        }
        return next;
      });

      pendingPatchRef.current = { ...pendingPatchRef.current, ...patch };
      if (saveTimerRef.current) {
        window.clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }

      if (immediate) {
        const payload = pendingPatchRef.current;
        pendingPatchRef.current = {};
        flushSettings(payload);
      } else {
        saveTimerRef.current = window.setTimeout(() => {
          const payload = pendingPatchRef.current;
          pendingPatchRef.current = {};
          flushSettings(payload);
        }, 320);
      }
    },
    [flushSettings]
  );

  const setLimiterEnabled = useCallback(
    (v: boolean) => updateSettings({ eqLimiterEnabled: v }),
    [updateSettings]
  );

  const t = useCallback(
    (key: TranslationKey) => translate(settings.language, key),
    [settings.language]
  );

  const triggerPwaInstall = useCallback(async () => {
    if (!deferredPrompt) return false;
    try {
      await deferredPrompt.prompt();
      const choice = await deferredPrompt.userChoice;
      setDeferredPrompt(null);
      return choice.outcome === 'accepted';
    } catch {
      return false;
    }
  }, [deferredPrompt]);

  const value = useMemo<SettingsContextValue>(
    () => ({
      settings,
      resolvedTheme,
      limiterEnabled,
      setLimiterEnabled,
      updateSettings,
      t,
      wasmReady,
      health,
      serverOnline,
      refreshHealth,
      canInstallPwa: deferredPrompt !== null,
      triggerPwaInstall,
    }),
    [
      settings,
      resolvedTheme,
      limiterEnabled,
      setLimiterEnabled,
      updateSettings,
      t,
      wasmReady,
      health,
      serverOnline,
      refreshHealth,
      deferredPrompt,
      triggerPwaInstall,
    ]
  );

  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
};

export function useSettings(): SettingsContextValue {
  const ctx = useContext(SettingsContext);
  if (!ctx) throw new Error('useSettings must be used inside SettingsProvider');
  return ctx;
}
