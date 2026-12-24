import React, { useEffect, useState } from 'react';
import {
  Smartphone,
  Download,
  Copy,
  Check,
  ShieldCheck,
  Cpu,
  HardDrive,
  QrCode,
  Sparkles,
  RefreshCw,
  MonitorDown,
} from 'lucide-react';
import { api } from '../api/client';
import type { ApkInfoResponse } from '../types/api';
import { QrCodeSvg } from './QrCodeSvg';
import { formatBytes } from '../lib/format';
import { useSettings } from '../store/SettingsContext';
import { useLibrary } from '../store/LibraryContext';
import { getAbsoluteOriginForBridge, getApiBaseUrl } from '../bridge/android';
import { APP_VERSION, versionCodeOf } from '../lib/version';

export const DownloadHubContent: React.FC = () => {
  const { t, canInstallPwa, triggerPwaInstall, health } = useSettings();
  const { showToast } = useLibrary();

  const [info, setInfo] = useState<ApkInfoResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [copied, setCopied] = useState(false);

  const loadInfo = async () => {
    setLoading(true);
    try {
      const res = await api.getApkInfo();
      setInfo(res);
    } catch {
      setInfo(null);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadInfo();
  }, []);

  const rawDownloadPath = info?.downloadUrl || api.getApkDownloadUrl();
  const apiBase = getApiBaseUrl();
  const downloadPath =
    rawDownloadPath.startsWith('http://') || rawDownloadPath.startsWith('https://')
      ? rawDownloadPath
      : apiBase && rawDownloadPath.startsWith('/') && !rawDownloadPath.startsWith(apiBase)
        ? `${apiBase}${rawDownloadPath}`
        : rawDownloadPath;
  const rawOrigin = getAbsoluteOriginForBridge();
  const lanIp = health?.localIp || health?.lanIp || null;
  const qrOrigin = (() => {
    if (!lanIp) return rawOrigin;
    try {
      const parsed = new URL(rawOrigin);
      if (parsed.hostname === '127.0.0.1' || parsed.hostname === 'localhost') {
        parsed.hostname = lanIp;
        return parsed.origin;
      }
    } catch {
      // ignore
    }
    return rawOrigin;
  })();

  const absoluteApkUrl =
    rawDownloadPath.startsWith('http://') || rawDownloadPath.startsWith('https://')
      ? rawDownloadPath
      : `${qrOrigin}${rawDownloadPath.startsWith('/') ? rawDownloadPath : `/${rawDownloadPath}`}`;

  const handleCopySha = async () => {
    if (!info?.sha256) return;
    try {
      await navigator.clipboard.writeText(info.sha256);
      setCopied(true);
      showToast(t('download.copied'), 'success');
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // ignore
    }
  };

  const handlePwa = async () => {
    const ok = await triggerPwaInstall();
    if (ok) showToast('Rinoto PWA installed!', 'success');
  };

  return (
    <div className="space-y-6">
      {/* Hero Banner */}
      <div className="relative overflow-hidden rounded-[28px] p-6 sm:p-8 glass-surface">
        <div
          className="pointer-events-none absolute -top-24 -right-24 w-72 h-72 rounded-full opacity-35 blur-3xl"
          style={{ background: 'var(--accent)' }}
        />
        <div className="relative z-10 grid grid-cols-1 lg:grid-cols-12 gap-6 items-center">
          <div className="lg:col-span-7 space-y-4">
            <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] text-xs font-bold">
              <Smartphone className="w-3.5 h-3.5" />
              <span>Android · arm64-v8a · Zero Telemetry</span>
            </div>
            <div className="flex items-center gap-4">
              <img
                src="/icons/rinoto-icon-192.png"
                alt="Rinoto"
                className="w-14 h-14 sm:w-16 sm:h-16 rounded-[16px] shadow-xl shrink-0"
              />
              <h1 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em]">
                {t('download.title')}
              </h1>
            </div>
            <p className="text-sm sm:text-base text-[var(--text-secondary)] max-w-xl leading-relaxed">
              {t('download.subtitle')}
            </p>

            {/* Primary Download CTA & Metadata Chips */}
            <div className="flex flex-wrap items-center gap-3 pt-2">
              {info?.available ? (
                <a
                  href={downloadPath}
                  download={info.fileName || `Aether-v${APP_VERSION}-arm64-v8a.apk`}
                  className="inline-flex items-center gap-2.5 px-6 py-3.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-bold text-sm shadow-xl hover:brightness-110 press-card"
                >
                  <Download className="w-4 h-4" />
                  <span>
                    {t('download.button')} (v{info.version})
                  </span>
                </a>
              ) : (
                <button
                  type="button"
                  onClick={() => void loadInfo()}
                  disabled={loading}
                  className="inline-flex items-center gap-2.5 px-6 py-3.5 rounded-full bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] font-semibold text-sm hover:bg-[var(--bg-surface-3)]"
                >
                  <RefreshCw className={`w-4 h-4 ${loading ? 'animate-spin' : ''}`} />
                  <span>{loading ? t('common.loading') : t('download.unavailable')}</span>
                </button>
              )}

              <button
                type="button"
                onClick={() => void handlePwa()}
                disabled={!canInstallPwa}
                className="inline-flex items-center gap-2 px-5 py-3.5 rounded-full bg-[var(--bg-surface-2)] hover:bg-[var(--bg-surface-3)] border border-[var(--border-subtle)] text-sm font-semibold disabled:opacity-60 press-card"
              >
                <MonitorDown className="w-4 h-4 text-[var(--accent)]" />
                <span>{t('download.installPwa')}</span>
              </button>
            </div>

            {!canInstallPwa && (
              <p className="text-xs text-[var(--text-muted)]">{t('download.pwaInstalled')}</p>
            )}

            {/* Metadata Pills */}
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5 pt-2">
              <div className="rounded-[14px] bg-[var(--bg-surface-2)]/80 px-3.5 py-2.5">
                <p className="text-[11px] text-[var(--text-muted)] font-semibold">Version</p>
                <p className="text-sm font-bold mt-0.5">
                  v{info?.version || APP_VERSION} ({info?.versionCode || versionCodeOf(APP_VERSION)})
                </p>
              </div>
              <div className="rounded-[14px] bg-[var(--bg-surface-2)]/80 px-3.5 py-2.5">
                <p className="text-[11px] text-[var(--text-muted)] font-semibold flex items-center gap-1">
                  <Cpu className="w-3 h-3" /> ABI
                </p>
                <p className="text-sm font-bold mt-0.5">{info?.abis?.join(', ') || 'arm64-v8a'}</p>
              </div>
              <div className="rounded-[14px] bg-[var(--bg-surface-2)]/80 px-3.5 py-2.5">
                <p className="text-[11px] text-[var(--text-muted)] font-semibold flex items-center gap-1">
                  <HardDrive className="w-3 h-3" /> Size
                </p>
                <p className="text-sm font-bold mt-0.5">
                  {info?.sizeBytes ? formatBytes(info.sizeBytes) : '—'}
                </p>
              </div>
              <div className="rounded-[14px] bg-[var(--bg-surface-2)]/80 px-3.5 py-2.5">
                <p className="text-[11px] text-[var(--text-muted)] font-semibold">Android SDK</p>
                <p className="text-sm font-bold mt-0.5">
                  {info?.minSdk || 26} – {info?.targetSdk || 35}
                </p>
              </div>
            </div>

            {/* SHA-256 Checksum Bar */}
            {info?.sha256 && (
              <div className="rounded-[16px] bg-[var(--bg-surface-2)]/85 border border-[var(--border-subtle)] p-3.5 flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <p className="text-[11px] font-bold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
                    <ShieldCheck className="w-3.5 h-3.5 text-[#30D158]" />
                    {t('download.sha256')}
                  </p>
                  <p className="text-xs font-mono text-[var(--text-secondary)] truncate mt-1">
                    {info.sha256}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => void handleCopySha()}
                  className="shrink-0 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[var(--bg-surface-3)] hover:bg-[var(--accent)] hover:text-[var(--on-accent)] text-xs font-semibold transition-colors"
                >
                  {copied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                  <span>{copied ? t('download.copied') : t('common.copy')}</span>
                </button>
              </div>
            )}
          </div>

          {/* Local Offline SVG QR Code Card */}
          <div className="lg:col-span-5 flex flex-col items-center justify-center text-center p-5 rounded-[24px] bg-[var(--bg-surface-2)]/70 border border-[var(--border-subtle)] space-y-3">
            <div className="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider text-[var(--text-secondary)]">
              <QrCode className="w-4 h-4 text-[var(--accent)]" />
              <span>{t('download.scanQr')}</span>
            </div>
            <QrCodeSvg value={absoluteApkUrl} size={208} />
            <p className="text-xs text-[var(--text-secondary)] max-w-[260px]">
              {t('download.scanQrHint')}
            </p>
            <p className="text-[11px] font-mono text-[var(--text-muted)] break-all max-w-[280px]">
              {absoluteApkUrl}
            </p>
          </div>
        </div>
      </div>

      {/* Android Sideload Guide & Architecture Highlights */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-4">
          <h2 className="text-lg font-bold flex items-center gap-2">
            <Sparkles className="w-5 h-5 text-[var(--accent)]" />
            {t('download.guideTitle')}
          </h2>
          <ol className="space-y-3 text-sm text-[var(--text-secondary)]">
            {(['download.step1', 'download.step2', 'download.step3', 'download.step4'] as const).map(
              (key, idx) => (
                <li key={key} className="flex items-start gap-3">
                  <span className="w-6 h-6 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] font-bold text-xs flex items-center justify-center shrink-0 mt-0.5">
                    {idx + 1}
                  </span>
                  <span className="leading-relaxed">{t(key)}</span>
                </li>
              )
            )}
          </ol>
        </div>

        <div className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 sm:p-6 space-y-4">
          <h2 className="text-lg font-bold flex items-center gap-2">
            <ShieldCheck className="w-5 h-5 text-[#30D158]" />
            {t('settings.privacy.title')}
          </h2>
          <ul className="space-y-3 text-sm text-[var(--text-secondary)]">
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
        </div>
      </div>
    </div>
  );
};
