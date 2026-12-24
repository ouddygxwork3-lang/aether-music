import React, { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Palette,
  Languages,
  Sliders,
  Server,
  ShieldCheck,
  Download,
  Upload,
  Check,
  Sparkles,
  Sun,
  Moon,
  Monitor,
  ArrowRight,
  RefreshCw,
  BatteryCharging,
} from 'lucide-react';
import { api } from '../api/client';
import { ACCENT_PRESETS, useSettings } from '../store/SettingsContext';
import { useLibrary } from '../store/LibraryContext';
import type { AppSettings, AudioQuality, ThemeMode } from '../types/api';
import {
  getNativeAppInfo,
  getRemoteServerUrl,
  isAndroidNative,
  isNativeBatteryUnrestricted,
  openNativeBatterySettings,
  setRemoteServerUrl,
  subscribeAppVisibility,
} from '../bridge/android';
import { saveFile } from '../lib/saveFile';
import { APP_VERSION } from '../lib/version';

const TRANSLATION_LANGS = [
  { code: 'th', label: 'ไทย (Thai)' },
  { code: 'en', label: 'English' },
  { code: 'ja', label: '日本語 (Japanese)' },
  { code: 'ko', label: '한국어 (Korean)' },
  { code: 'zh-CN', label: '中文 (Chinese)' },
  { code: 'es', label: 'Español' },
  { code: 'fr', label: 'Français' },
];

const BACKUP_FORMAT = 'rinoto-backup-v1';
const ACCEPTED_BACKUP_FORMATS = new Set(['rinoto-backup-v1', 'aether-backup-v1']);

export const SettingsPage: React.FC = () => {
  const { settings, resolvedTheme, updateSettings, health, serverOnline, refreshHealth, t } =
    useSettings();
  const { likedTracks, playlists, refreshAll, showToast } = useLibrary();
  const navigate = useNavigate();

  const androidMode = isAndroidNative();
  const appInfo = getNativeAppInfo();
  const [remoteUrl, setRemoteUrl] = useState<string>(() => getRemoteServerUrl());
  const [batteryUnrestricted, setBatteryUnrestricted] = useState<boolean | null>(() =>
    androidMode ? isNativeBatteryUnrestricted() : null
  );
  const restoreInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!androidMode) return;
    setBatteryUnrestricted(isNativeBatteryUnrestricted());
    return subscribeAppVisibility((visible) => {
      if (visible) {
        setBatteryUnrestricted(isNativeBatteryUnrestricted());
      }
    });
  }, [androidMode]);

  const handleSaveRemoteUrl = () => {
    const trimmed = remoteUrl.trim();
    const ok = setRemoteServerUrl(trimmed);
    if (ok) {
      showToast(t('settings.remoteServerSaved'), 'success');
      window.setTimeout(() => window.location.reload(), 650);
    } else {
      showToast('Invalid server URL (must be http:// or https://)', 'error');
    }
  };

  const handleExportBackup = async () => {
    try {
      const detailedPlaylists = await Promise.all(
        playlists.map((p) => api.getPlaylist(p.id).then((r) => r.playlist))
      );
      // The server sends this secret along with the settings; a backup file gets copied and shared.
      const { translateApiKey: _secret, ...safeSettings } = settings as AppSettings & { translateApiKey?: string };
      const payload = {
        format: BACKUP_FORMAT,
        exportedAt: new Date().toISOString(),
        settings: safeSettings,
        likes: likedTracks,
        playlists: detailedPlaylists,
      };
      const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' });
      const fileName = `rinoto-library-backup-${new Date().toISOString().slice(0, 10)}.json`;
      await saveFile(blob, fileName, 'settings.backup.export', (key, tone) => showToast(t(key), tone));
    } catch {
      showToast('Failed to export backup', 'error');
    }
  };

  const handleRestoreBackup = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    const backup = await file.text().then(JSON.parse).catch(() => null);
    if (!ACCEPTED_BACKUP_FORMATS.has(backup?.format)) {
      showToast(t('settings.backup.invalid'), 'error');
      return;
    }
    if (backup.settings) {
      updateSettings(backup.settings, true);
    }
    let failed = 0;
    for (const track of Array.isArray(backup.likes) ? backup.likes : []) {
      await api.likeTrack(track).catch(() => failed++);
    }
    for (const pl of Array.isArray(backup.playlists) ? backup.playlists : []) {
      try {
        const tracks = (pl.tracks ?? []).map((entry: { track?: unknown }) => entry.track ?? entry);
        const { playlist } = await api.createPlaylist(pl.name, pl.description || '', tracks);
        // The server leaves out songs it does not accept without calling it an error.
        failed += tracks.length - playlist.tracks.length;
      } catch {
        failed++;
      }
    }
    await refreshAll();
    if (failed > 0) {
      showToast(`${t('settings.backup.partial')} (${failed})`, 'error');
    } else {
      showToast(t('settings.backup.restored'), 'success');
    }
  };

  return (
    <div className="space-y-6 pb-10 max-w-4xl">
      <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em]">
        {t('settings.title')}
      </h1>

      {/* 1. Appearance (Theme + 8 Accents + Liquid Glass + Reduce Motion) */}
      <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-5">
        <h2 className="text-lg font-bold flex items-center gap-2">
          <Palette className="w-5 h-5 text-[var(--accent)]" />
          {t('settings.appearance')}
        </h2>

        {/* Theme Mode */}
        <div className="space-y-2.5">
          <p className="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)]">
            {t('settings.theme')}
          </p>
          <div className="grid grid-cols-3 gap-2.5">
            {(
              [
                { key: 'dark', label: t('settings.theme.dark'), icon: Moon },
                { key: 'light', label: t('settings.theme.light'), icon: Sun },
                { key: 'system', label: t('settings.theme.system'), icon: Monitor },
              ] as Array<{ key: ThemeMode; label: string; icon: React.ComponentType<{ className?: string }> }>
            ).map(({ key, label, icon: Icon }) => {
              const active = settings.theme === key;
              return (
                <button
                  key={key}
                  type="button"
                  onClick={() => updateSettings({ theme: key }, true)}
                  className={`flex items-center justify-center gap-2 py-3 px-3 rounded-[16px] text-xs sm:text-sm font-bold border transition-all press-card ${
                    active
                      ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)]'
                      : 'bg-[var(--bg-surface-2)] border-transparent text-[var(--text-secondary)]'
                  }`}
                >
                  <Icon className="w-4 h-4" />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* 9 Curated Accent Presets (§8.2) */}
        <div className="space-y-2.5">
          <p className="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)]">
            {t('settings.accent')}
          </p>
          <div className="grid grid-cols-3 sm:grid-cols-9 gap-2.5">
            {ACCENT_PRESETS.map((preset) => {
              const active = settings.accent === preset.key;
              const hex = resolvedTheme === 'light' ? preset.lightHex : preset.darkHex;
              return (
                <button
                  key={preset.key}
                  type="button"
                  onClick={() => updateSettings({ accent: preset.key }, true)}
                  className={`flex flex-col items-center gap-1.5 p-2 rounded-[14px] transition-all press-card ${
                    active ? 'bg-[var(--bg-surface-2)] ring-2 ring-[var(--accent)]' : 'hover:bg-[var(--bg-surface-2)]/60'
                  }`}
                >
                  <span
                    className="w-8 h-8 rounded-full flex items-center justify-center shadow-md"
                    style={{ backgroundColor: hex }}
                  >
                    {active && (
                      <Check
                        className={`w-4 h-4 ${
                          preset.key === 'celadon' && resolvedTheme === 'dark'
                            ? 'text-[#061416]'
                            : 'text-white'
                        }`}
                      />
                    )}
                  </span>
                  <span className="text-[11px] font-semibold truncate w-full text-center">
                    {t(`accent.${preset.key}`)}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Liquid Glass & Reduce Motion Toggles */}
        <div className="space-y-3 pt-2 border-t border-[var(--border-subtle)]">
          <div className="flex items-center justify-between gap-4">
            <div>
              <p className="text-sm font-semibold">{t('settings.liquidGlass')}</p>
              <p className="text-xs text-[var(--text-muted)]">
                backdrop-filter vibrancy & specular rims
              </p>
            </div>
            <button
              type="button"
              onClick={() => updateSettings({ liquidGlass: !settings.liquidGlass }, true)}
              className={`relative w-12 h-7 rounded-full transition-colors ${
                settings.liquidGlass ? 'bg-[var(--accent)]' : 'bg-[var(--bg-surface-3)]'
              }`}
            >
              <span
                className={`absolute top-0.5 left-0.5 w-6 h-6 rounded-full bg-white shadow transition-transform ${
                  settings.liquidGlass ? 'translate-x-5' : ''
                }`}
              />
            </button>
          </div>

          <div className="flex items-center justify-between gap-4">
            <div>
              <p className="text-sm font-semibold">{t('settings.reduceMotion')}</p>
              <p className="text-xs text-[var(--text-muted)]">
                Static OKLCH swirl backdrop & fast fades
              </p>
            </div>
            <button
              type="button"
              onClick={() => updateSettings({ reduceMotion: !settings.reduceMotion }, true)}
              className={`relative w-12 h-7 rounded-full transition-colors ${
                settings.reduceMotion ? 'bg-[var(--accent)]' : 'bg-[var(--bg-surface-3)]'
              }`}
            >
              <span
                className={`absolute top-0.5 left-0.5 w-6 h-6 rounded-full bg-white shadow transition-transform ${
                  settings.reduceMotion ? 'translate-x-5' : ''
                }`}
              />
            </button>
          </div>
        </div>
      </section>

      {/* 2. Language & Lyrics Translation */}
      <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-4">
        <h2 className="text-lg font-bold flex items-center gap-2">
          <Languages className="w-5 h-5 text-[var(--accent)]" />
          {t('settings.language')}
        </h2>

        <div className="grid grid-cols-2 gap-3">
          <button
            type="button"
            onClick={() => updateSettings({ language: 'th' }, true)}
            className={`py-3.5 px-4 rounded-[16px] font-bold text-sm border transition-all press-card ${
              settings.language === 'th'
                ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)]'
                : 'bg-[var(--bg-surface-2)] border-transparent'
            }`}
          >
            🇹🇭 ภาษาไทย (Thai)
          </button>
          <button
            type="button"
            onClick={() => updateSettings({ language: 'en' }, true)}
            className={`py-3.5 px-4 rounded-[16px] font-bold text-sm border transition-all press-card ${
              settings.language === 'en'
                ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)]'
                : 'bg-[var(--bg-surface-2)] border-transparent'
            }`}
          >
            🌐 English
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-2 border-t border-[var(--border-subtle)]">
          <span className="text-sm font-semibold">{t('settings.lyricsLang')}</span>
          <select
            value={settings.lyricsTranslationLang}
            onChange={(e) => updateSettings({ lyricsTranslationLang: e.target.value }, true)}
            className="px-3.5 py-2 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm font-semibold outline-none"
          >
            {TRANSLATION_LANGS.map((l) => (
              <option key={l.code} value={l.code}>
                {l.label}
              </option>
            ))}
          </select>
        </div>
      </section>

      {/* 3. Audio Engine */}
      <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-5">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-bold flex items-center gap-2">
            <Sliders className="w-5 h-5 text-[var(--accent)]" />
            {t('settings.audio')}
          </h2>
          <button
            type="button"
            onClick={() => navigate('/equalizer')}
            className="inline-flex items-center gap-1.5 text-xs font-bold text-[var(--accent)] hover:underline"
          >
            <span>{t('eq.title')}</span>
            <ArrowRight className="w-3.5 h-3.5" />
          </button>
        </div>

        <div className="space-y-2">
          <p className="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)]">
            {t('settings.quality')}
          </p>
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
            {(['auto', 'high', 'standard', 'low'] as AudioQuality[]).map((q) => (
              <button
                key={q}
                type="button"
                onClick={() => updateSettings({ audioQuality: q }, true)}
                className={`py-2.5 px-3 rounded-[14px] text-xs font-bold border transition-all ${
                  settings.audioQuality === q
                    ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent)]'
                    : 'bg-[var(--bg-surface-2)] border-transparent text-[var(--text-secondary)]'
                }`}
              >
                {t(`settings.quality.${q}`)}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-2 pt-2 border-t border-[var(--border-subtle)]">
          <div className="flex items-center justify-between text-sm font-semibold">
            <span>{t('settings.crossfade')} (Automix)</span>
            <span className="font-mono text-[var(--accent)]">
              {settings.crossfadeSeconds === 0
                ? t('player.sleepOff')
                : `${settings.crossfadeSeconds}${t('common.seconds')}`}
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={12}
            step={1}
            value={settings.crossfadeSeconds}
            onChange={(e) =>
              updateSettings({ crossfadeSeconds: parseInt(e.target.value, 10) })
            }
            className="w-full aether-slider"
          />
        </div>

        {androidMode && (
          <div className="pt-3 border-t border-[var(--border-subtle)] flex flex-col sm:flex-row sm:items-center justify-between gap-3">
            <div className="space-y-1">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-sm font-semibold flex items-center gap-1.5">
                  <BatteryCharging className="w-4 h-4 text-[var(--accent)]" />
                  {t('settings.battery.title')}
                </span>
                {batteryUnrestricted !== null && (
                  <span
                    className={`px-2 py-0.5 rounded-full text-[11px] font-bold ${
                      batteryUnrestricted
                        ? 'bg-[#30D158]/15 text-[#30D158]'
                        : 'bg-[#FF9F0A]/15 text-[#FF9F0A]'
                    }`}
                  >
                    {batteryUnrestricted
                      ? t('settings.battery.unrestricted')
                      : t('settings.battery.optimized')}
                  </span>
                )}
              </div>
              <p className="text-xs text-[var(--text-muted)] max-w-xl">
                {t('settings.battery.desc')}
              </p>
            </div>
            <button
              type="button"
              onClick={() => openNativeBatterySettings()}
              className="shrink-0 inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-[12px] bg-[var(--bg-surface-2)] hover:bg-[var(--bg-surface-3)] border border-[var(--border-subtle)] text-xs font-bold press-card"
            >
              <BatteryCharging className="w-3.5 h-3.5 text-[var(--accent)]" />
              <span>{t('settings.battery.button')}</span>
            </button>
          </div>
        )}
      </section>

      {/* 4. Server Connection & Android Remote Server Override */}
      <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-bold flex items-center gap-2">
            <Server className="w-5 h-5 text-[var(--accent)]" />
            {t('settings.server')}
          </h2>
          <button
            type="button"
            onClick={() => void refreshHealth()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            <span>{serverOnline ? t('settings.serverOnline') : t('settings.serverOffline')}</span>
          </button>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-3 gap-3 text-xs">
          <div className="rounded-[14px] bg-[var(--bg-surface-2)] p-3">
            <p className="text-[var(--text-muted)]">Platform</p>
            <p className="font-bold mt-0.5 uppercase">
              {androidMode ? 'Android Native (JNI)' : health?.platform || 'Web / Desktop'}
            </p>
          </div>
          <div className="rounded-[14px] bg-[var(--bg-surface-2)] p-3">
            <p className="text-[var(--text-muted)]">Endpoint</p>
            <p className="font-mono font-bold mt-0.5 truncate">
              {androidMode && appInfo.localPort
                ? `127.0.0.1:${appInfo.localPort}`
                : window.location.host}
            </p>
          </div>
          <div className="rounded-[14px] bg-[var(--bg-surface-2)] p-3">
            <p className="text-[var(--text-muted)]">Engine Version</p>
            <p className="font-mono font-bold mt-0.5">v{health?.version || APP_VERSION}</p>
          </div>
        </div>

        {androidMode && (
          <div className="pt-3 border-t border-[var(--border-subtle)] space-y-2">
            <label className="block text-sm font-semibold">{t('settings.remoteServer')}</label>
            <p className="text-xs text-[var(--text-muted)]">{t('settings.remoteServerHint')}</p>
            <div className="flex gap-2">
              <input
                type="url"
                value={remoteUrl}
                onChange={(e) => setRemoteUrl(e.target.value)}
                placeholder="http://192.168.1.50:8787"
                className="flex-1 px-3.5 py-2.5 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm font-mono outline-none focus:border-[var(--accent)]"
              />
              <button
                type="button"
                onClick={handleSaveRemoteUrl}
                className="px-5 py-2.5 rounded-[12px] bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold"
              >
                {t('common.save')}
              </button>
            </div>
          </div>
        )}
      </section>

      {/* 5. Library Backup & Restore */}
      <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-4">
        <h2 className="text-lg font-bold flex items-center gap-2">
          <Sparkles className="w-5 h-5 text-[var(--accent)]" />
          {t('settings.backup.title')}
        </h2>
        <div className="flex flex-wrap gap-3">
          <button
            type="button"
            onClick={() => void handleExportBackup()}
            className="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-[var(--bg-surface-2)] hover:bg-[var(--bg-surface-3)] text-xs sm:text-sm font-semibold press-card"
          >
            <Download className="w-4 h-4 text-[var(--accent)]" />
            <span>{t('settings.backup.export')}</span>
          </button>
          <button
            type="button"
            onClick={() => restoreInputRef.current?.click()}
            className="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-[var(--bg-surface-2)] hover:bg-[var(--bg-surface-3)] text-xs sm:text-sm font-semibold press-card"
          >
            <Upload className="w-4 h-4 text-[#30D158]" />
            <span>{t('settings.backup.import')}</span>
          </button>
          <input
            ref={restoreInputRef}
            type="file"
            accept=".json"
            onChange={(e) => void handleRestoreBackup(e)}
            className="hidden"
          />
        </div>
      </section>

      {/* 6. Privacy & Security Guarantee Card (§9) */}
      <section className="rounded-[24px] glass-surface p-5 sm:p-6 space-y-3 border border-[#30D158]/25">
        <h2 className="text-lg font-bold flex items-center gap-2">
          <ShieldCheck className="w-5 h-5 text-[#30D158]" />
          {t('settings.privacy.title')}
        </h2>
        <ul className="space-y-2 text-sm text-[var(--text-secondary)]">
          <li className="flex items-start gap-2.5">
            <Check className="w-4 h-4 text-[#30D158] shrink-0 mt-0.5" />
            <span>{t('settings.privacy.zeroTelemetry')}</span>
          </li>
          <li className="flex items-start gap-2.5">
            <Check className="w-4 h-4 text-[#30D158] shrink-0 mt-0.5" />
            <span>{t('settings.privacy.noLockout')}</span>
          </li>
          <li className="flex items-start gap-2.5">
            <Check className="w-4 h-4 text-[#30D158] shrink-0 mt-0.5" />
            <span>{t('settings.privacy.localOnly')}</span>
          </li>
          <li className="flex items-start gap-2.5">
            <Check className="w-4 h-4 text-[#30D158] shrink-0 mt-0.5" />
            <span>{t('settings.privacy.openSource')}</span>
          </li>
        </ul>
      </section>
    </div>
  );
};
