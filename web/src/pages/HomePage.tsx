import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Sparkles,
  Smartphone,
  RefreshCw,
  Play,
  ArrowRight,
  HardDrive,
  Clock,
  ChevronDown,
} from 'lucide-react';
import { api } from '../api/client';
import type { Shelf, Track } from '../types/api';
import { useSettings } from '../store/SettingsContext';
import { useLibrary } from '../store/LibraryContext';
import { usePlayer } from '../store/PlayerContext';
import { ShelfCarousel } from '../components/ShelfCarousel';
import { ArtworkImage } from '../components/ArtworkImage';
import { getTimeGreetingKey } from '../lib/format';
import { isAndroidNative } from '../bridge/android';

export const HomePage: React.FC = () => {
  const { settings, t } = useSettings();
  const { history, localTracks, setDownloadModalOpen } = useLibrary();
  const { playTrack } = usePlayer();
  const navigate = useNavigate();

  const [shelves, setShelves] = useState<Shelf[]>([]);
  const [continuation, setContinuation] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadHome = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.getHome({ lang: settings.language });
      setShelves(res.shelves ?? []);
      setContinuation(res.continuation ?? null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load home feed');
    } finally {
      setLoading(false);
    }
  }, [settings.language]);

  useEffect(() => {
    void loadHome();
  }, [loadHome]);

  const loadMore = async () => {
    if (!continuation || loadingMore) return;
    setLoadingMore(true);
    try {
      const res = await api.getHome({ continuation, lang: settings.language });
      setShelves((prev) => [...prev, ...(res.shelves ?? [])]);
      setContinuation(res.continuation ?? null);
    } catch {
      // ignore transient continuation error
    } finally {
      setLoadingMore(false);
    }
  };

  // Deduplicated recently played tracks from local SQLite history
  const recentTracks = useMemo(() => {
    const seen = new Set<string>();
    const list: Track[] = [];
    for (const h of history) {
      if (!seen.has(h.track.videoId)) {
        seen.add(h.track.videoId);
        list.push(h.track);
      }
      if (list.length >= 10) break;
    }
    return list;
  }, [history]);

  return (
    <div className="space-y-9 pb-6">
      {/* Greeting Header */}
      <div className="flex items-end justify-between gap-4">
        <div>
          <p className="text-xs font-bold uppercase tracking-[0.1em] text-[var(--accent)] mb-1">
            {t('home.title')}
          </p>
          <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em] leading-tight">
            {t(getTimeGreetingKey())}
          </h1>
        </div>
        <button
          type="button"
          onClick={() => void loadHome()}
          disabled={loading}
          className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs font-semibold hover:bg-[var(--bg-surface-2)] press-card"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin' : ''}`} />
          <span className="hidden sm:inline">{t('common.retry')}</span>
        </button>
      </div>

      {/* Recently Played Strip */}
      {recentTracks.length > 0 && (
        <section className="space-y-3.5">
          <div className="flex items-center gap-2">
            <Clock className="w-4 h-4 text-[var(--accent)]" />
            <h2 className="text-[20px] font-bold tracking-[-0.01em]">
              {t('home.recentlyPlayed')}
            </h2>
          </div>
          <div className="flex gap-3.5 overflow-x-auto pb-2 no-scrollbar snap-x">
            {recentTracks.map((tr, i) => (
              <button
                key={tr.videoId}
                type="button"
                onClick={() => void playTrack(tr, recentTracks, i)}
                className="group w-[138px] sm:w-[156px] shrink-0 snap-start text-left press-card"
              >
                <div className="relative aspect-square mb-2">
                  <ArtworkImage
                    src={tr.thumbnailUrl}
                    alt={tr.title}
                    sizeHint={480}
                    rounded="md"
                    className="w-full h-full shadow-md"
                  />
                  <span className="absolute bottom-2 right-2 w-9 h-9 rounded-full bg-[var(--accent)] text-[var(--on-accent)] flex items-center justify-center shadow-lg opacity-0 group-hover:opacity-100 transition-opacity">
                    <Play className="w-4 h-4 fill-current ml-0.5" />
                  </span>
                </div>
                <p className="text-sm font-semibold truncate">{tr.title}</p>
                <p className="text-xs text-[var(--text-secondary)] truncate">{tr.artist}</p>
              </button>
            ))}
          </div>
        </section>
      )}

      {/* Primary InnerTube Home Shelves */}
      {loading && shelves.length === 0 ? (
        <div className="space-y-8 animate-pulse">
          {[1, 2, 3].map((row) => (
            <div key={row} className="space-y-3">
              <div className="h-6 w-44 rounded-full bg-[var(--bg-surface-2)]" />
              <div className="flex gap-4 overflow-hidden">
                {[1, 2, 3, 4, 5].map((card) => (
                  <div key={card} className="w-[168px] shrink-0 space-y-2.5">
                    <div className="aspect-square rounded-[16px] bg-[var(--bg-surface-2)]" />
                    <div className="h-4 w-3/4 rounded-full bg-[var(--bg-surface-2)]" />
                    <div className="h-3 w-1/2 rounded-full bg-[var(--bg-surface-2)]" />
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>
      ) : error && shelves.length === 0 ? (
        <div className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-6 sm:p-8 text-center space-y-4">
          <p className="text-sm text-[var(--text-secondary)] max-w-md mx-auto">
            {t('home.empty')}
          </p>
          <p className="text-xs font-mono text-[var(--text-muted)]">{error}</p>
          <div className="flex flex-wrap items-center justify-center gap-3">
            <button
              type="button"
              onClick={() => void loadHome()}
              className="px-5 py-2.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-sm font-bold press-card"
            >
              {t('common.retry')}
            </button>
            <button
              type="button"
              onClick={() => navigate('/local')}
              className="inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-[var(--bg-surface-2)] text-sm font-semibold press-card"
            >
              <HardDrive className="w-4 h-4 text-[var(--accent)]" />
              <span>
                {t('nav.local')} ({localTracks.length})
              </span>
            </button>
          </div>
        </div>
      ) : (
        <div className="space-y-9">
          {shelves.map((shelf, idx) => (
            <ShelfCarousel key={`${shelf.id}-${idx}`} shelf={shelf} />
          ))}

          {continuation && (
            <div className="flex justify-center pt-2">
              <button
                type="button"
                disabled={loadingMore}
                onClick={() => void loadMore()}
                className="inline-flex items-center gap-2 px-6 py-2.5 rounded-full glass-surface text-sm font-bold hover:brightness-110 press-card disabled:opacity-50"
              >
                <ChevronDown className={`w-4 h-4 ${loadingMore ? 'animate-bounce' : ''}`} />
                <span>{loadingMore ? t('common.loading') : t('home.loadMore')}</span>
              </button>
            </div>
          )}
        </div>
      )}

      {/* Feature Banners: On-Device Replay + Get Android APK / Install App */}
      <section className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-2">
        {/* Replay Stories Banner */}
        <button
          type="button"
          onClick={() => navigate('/replay')}
          className="group relative overflow-hidden rounded-[24px] p-6 text-left glass-surface press-card"
        >
          <div className="pointer-events-none absolute -top-12 -right-12 w-44 h-44 rounded-full bg-[var(--accent)] opacity-25 blur-3xl group-hover:opacity-40 transition-opacity" />
          <div className="relative z-10 flex items-start justify-between gap-4">
            <div className="space-y-2">
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] text-[11px] font-bold">
                <Sparkles className="w-3.5 h-3.5" />
                Replay Stories
              </span>
              <h3 className="text-xl font-extrabold tracking-[-0.015em]">
                {t('home.replayBanner.title')}
              </h3>
              <p className="text-xs sm:text-sm text-[var(--text-secondary)] max-w-sm leading-relaxed">
                {t('home.replayBanner.subtitle')}
              </p>
            </div>
            <span className="w-10 h-10 rounded-full bg-[var(--glass-pill-active)] flex items-center justify-center shrink-0 group-hover:translate-x-0.5 transition-transform">
              <ArrowRight className="w-4 h-4" />
            </span>
          </div>
        </button>

        {/* Subtle Get Android APK / Install App Banner */}
        {!isAndroidNative() && (
          <div className="relative overflow-hidden rounded-[24px] p-6 glass-surface flex items-center justify-between gap-4">
            <div className="pointer-events-none absolute -bottom-14 -right-10 w-44 h-44 rounded-full bg-[#0A84FF] opacity-20 blur-3xl" />
            <div className="relative z-10 space-y-2">
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-[#0A84FF]/15 text-[#40C8E0] text-[11px] font-bold">
                <Smartphone className="w-3.5 h-3.5" />
                Android APK & PWA
              </span>
              <h3 className="text-xl font-extrabold tracking-[-0.015em]">
                {t('home.apkBanner.title')}
              </h3>
              <p className="text-xs sm:text-sm text-[var(--text-secondary)] max-w-sm leading-relaxed">
                {t('home.apkBanner.subtitle')}
              </p>
              <div className="pt-1 flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setDownloadModalOpen(true)}
                  className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold shadow-md hover:brightness-110 press-card"
                >
                  <span>{t('home.apkBanner.cta')}</span>
                  <ArrowRight className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => navigate('/download')}
                  className="px-3.5 py-2 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold hover:bg-[var(--bg-surface-3)]"
                >
                  /download
                </button>
              </div>
            </div>
          </div>
        )}
      </section>
    </div>
  );
};
