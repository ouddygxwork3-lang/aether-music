import React, { useEffect, useState } from 'react';
import { LogIn } from 'lucide-react';
import { api, ApiError } from '../api/client';
import {
  getRemoteServerUrl,
  pushNativePlaybackState,
  setNativeTransitioning,
  setRemoteServerUrl,
} from '../bridge/android';
import type { TranslationKey } from '../i18n';
import { useSettings } from '../store/SettingsContext';

/** Shown when a server started with `AETHER_PASSWORD` answers 401. */
export const LoginPage: React.FC = () => {
  const { t } = useSettings();
  const [password, setPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<TranslationKey | null>(null);

  // A 401 during playback unloads the player before it can report the stop, which would leave the
  // Android service holding its notification and wake lock.
  useEffect(() => {
    setNativeTransitioning(false);
    pushNativePlaybackState(false, 0, 0, 1);
  }, []);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api.login(password);
      window.location.assign('/');
    } catch (err) {
      setError(err instanceof ApiError && err.status === 401 ? 'login.wrong' : 'login.failed');
      setBusy(false);
    }
  };

  return (
    <main className="min-h-screen flex items-center justify-center p-6 bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <form
        onSubmit={(e) => void submit(e)}
        className="w-full max-w-sm rounded-[24px] glass-card p-6 space-y-4"
      >
        <div className="flex items-center gap-3">
          <img
            src="/icons/rinoto-icon-192.png"
            alt="Rinoto"
            className="w-12 h-12 rounded-[13px] shadow-md shrink-0"
          />
          <div>
            <h1 className="text-xl font-bold leading-tight">{t('login.title')}</h1>
            <p className="text-xs font-medium text-[var(--text-muted)]">{t('brand.tagline')}</p>
          </div>
        </div>
        <label className="block space-y-1.5">
          <span className="text-sm font-semibold">{t('login.password')}</span>
          <input
            type="password"
            autoComplete="current-password"
            autoFocus
            required
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className="w-full px-3.5 py-2.5 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm outline-none focus:border-[var(--accent)]"
          />
        </label>
        {error && (
          <p role="alert" className="text-sm text-[var(--accent)]">
            {t(error)}
          </p>
        )}
        <button
          type="submit"
          disabled={busy}
          className="w-full inline-flex items-center justify-center gap-2 px-5 py-3 rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-bold text-sm disabled:opacity-60 press-card"
        >
          <LogIn className="w-4 h-4" />
          <span>{t('login.submit')}</span>
        </button>
        {getRemoteServerUrl() && (
          <button
            type="button"
            onClick={() => setRemoteServerUrl('')}
            className="w-full px-5 py-2.5 rounded-full text-sm font-semibold text-[var(--text-secondary)]"
          >
            {t('login.useLocal')}
          </button>
        )}
      </form>
    </main>
  );
};
