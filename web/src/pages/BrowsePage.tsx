import React, { useEffect, useState } from 'react';
import { useNavigate, useParams, useSearchParams } from 'react-router-dom';
import { ArrowLeft, Play, Shuffle, Users, Loader2, ChevronDown } from 'lucide-react';
import { api, artworkProxyUrl } from '../api/client';
import type { BrowseResponse, SwirlPalette } from '../types/api';
import { DEFAULT_SWIRL_PALETTE, extractPaletteFromImageUrl } from '../lib/wasmDsp';
import { ArtworkImage } from '../components/ArtworkImage';
import { TrackRow } from '../components/TrackRow';
import { ShelfCarousel } from '../components/ShelfCarousel';
import { usePlayer } from '../store/PlayerContext';
import { useSettings } from '../store/SettingsContext';

export const BrowsePage: React.FC = () => {
  const { browseId } = useParams<{ browseId: string }>();
  const [searchParams] = useSearchParams();
  const params = searchParams.get('params');
  const navigate = useNavigate();

  const { playTrack } = usePlayer();
  const { t } = useSettings();

  const [data, setData] = useState<BrowseResponse | null>(null);
  const [palette, setPalette] = useState<SwirlPalette>(DEFAULT_SWIRL_PALETTE);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!browseId) return;
    let cancelled = false;
    setLoading(true);
    setError(null);

    void api
      .browse(browseId, params)
      .then((res) => {
        if (cancelled) return;
        setData(res);
        if (res.thumbnailUrl) {
          void extractPaletteFromImageUrl(artworkProxyUrl(res.thumbnailUrl, 160)).then((pal) => {
            if (!cancelled) setPalette(pal);
          });
        }
      })
      .catch((err) => {
        if (!cancelled) setError(err instanceof Error ? err.message : 'Failed to load item');
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [browseId, params]);

  const handleLoadMore = async () => {
    if (!browseId || !data?.continuation || loadingMore) return;
    setLoadingMore(true);
    try {
      const more = await api.browse(browseId, params, data.continuation);
      setData((prev) =>
        prev
          ? {
              ...prev,
              tracks: [...prev.tracks, ...more.tracks],
              shelves: [...prev.shelves, ...more.shelves],
              continuation: more.continuation,
            }
          : more
      );
    } catch {
      // ignore
    } finally {
      setLoadingMore(false);
    }
  };

  if (loading) {
    return (
      <div className="py-24 flex flex-col items-center justify-center gap-3">
        <Loader2 className="w-8 h-8 animate-spin text-[var(--accent)]" />
        <p className="text-sm text-[var(--text-secondary)]">{t('common.loading')}</p>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="py-20 text-center space-y-4">
        <p className="text-sm text-[var(--text-secondary)]">{error || 'Item not found'}</p>
        <button
          type="button"
          onClick={() => navigate(-1)}
          className="px-5 py-2.5 rounded-full bg-[var(--bg-surface-2)] text-sm font-semibold"
        >
          Back
        </button>
      </div>
    );
  }

  const handlePlayAll = () => {
    if (data.tracks.length > 0) {
      void playTrack(data.tracks[0], data.tracks, 0);
    }
  };

  const handleShuffle = () => {
    if (data.tracks.length === 0) return;
    const copy = [...data.tracks];
    for (let i = copy.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [copy[i], copy[j]] = [copy[j], copy[i]];
    }
    void playTrack(copy[0], copy, 0);
  };

  return (
    <div className="space-y-8 pb-8">
      {/* Full-Bleed Blurred OKLCH-Tinted Hero Header */}
      <div
        className="relative overflow-hidden rounded-[28px] p-6 sm:p-8 border border-white/10"
        style={{
          background: `linear-gradient(135deg, ${palette.swirlColors[1]}55 0%, ${palette.swirlColors[0]}88 55%, ${palette.swirlColors[3]}EE 100%)`,
        }}
      >
        <button
          type="button"
          onClick={() => navigate(-1)}
          className="mb-5 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-black/30 hover:bg-black/45 text-white text-xs font-semibold backdrop-blur-md"
        >
          <ArrowLeft className="w-4 h-4" />
          <span>Back</span>
        </button>

        <div className="flex flex-col sm:flex-row items-center sm:items-end gap-6 text-white">
          <ArtworkImage
            src={data.thumbnailUrl}
            alt={data.title}
            sizeHint={720}
            rounded={data.type === 'artist' ? 'full' : 'lg'}
            priority
            className="w-44 h-44 sm:w-52 sm:h-52 shadow-2xl"
          />

          <div className="flex-1 min-w-0 text-center sm:text-left space-y-2.5">
            <span className="inline-block text-[11px] font-bold uppercase tracking-[0.12em] px-2.5 py-0.5 rounded-full bg-white/15 backdrop-blur-md">
              {data.type}
            </span>
            <h1 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em] leading-tight">
              {data.title}
            </h1>
            {data.subtitle && (
              <p className="text-sm sm:text-base text-white/80 font-medium">{data.subtitle}</p>
            )}
            {(data.subscriberCount || data.monthlyListeners) && (
              <p className="text-xs text-white/75 flex items-center justify-center sm:justify-start gap-2">
                <Users className="w-3.5 h-3.5" />
                <span>{[data.subscriberCount, data.monthlyListeners].filter(Boolean).join(' · ')}</span>
              </p>
            )}
            {data.description && (
              <p className="text-xs text-white/70 line-clamp-2 max-w-2xl">{data.description}</p>
            )}

            {data.tracks.length > 0 && (
              <div className="flex flex-wrap items-center justify-center sm:justify-start gap-3 pt-2">
                <button
                  type="button"
                  onClick={handlePlayAll}
                  className="inline-flex items-center gap-2 px-6 py-3 rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-bold text-sm shadow-xl hover:brightness-110 press-card"
                >
                  <Play className="w-4 h-4 fill-current" />
                  <span>{t('player.playAll')}</span>
                </button>
                <button
                  type="button"
                  onClick={handleShuffle}
                  className="inline-flex items-center gap-2 px-5 py-3 rounded-full bg-white/16 hover:bg-white/25 text-white font-bold text-sm backdrop-blur-md press-card"
                >
                  <Shuffle className="w-4 h-4" />
                  <span>{t('player.shuffle')}</span>
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Tracklist */}
      {data.tracks.length > 0 && (
        <section className="rounded-[22px] bg-[var(--bg-surface)]/80 border border-[var(--border-subtle)] p-2 sm:p-3 space-y-0.5">
          {data.tracks.map((tr, idx) => (
            <TrackRow
              key={`${tr.videoId}-${idx}`}
              track={tr}
              index={idx}
              showIndex
              onPlay={() => void playTrack(tr, data.tracks, idx)}
            />
          ))}
        </section>
      )}

      {/* Related Carousels */}
      {data.shelves.length > 0 && (
        <div className="space-y-8">
          {data.shelves.map((shelf, idx) => (
            <ShelfCarousel key={`${shelf.id}-${idx}`} shelf={shelf} />
          ))}
        </div>
      )}

      {data.continuation && (
        <div className="flex justify-center">
          <button
            type="button"
            disabled={loadingMore}
            onClick={() => void handleLoadMore()}
            className="inline-flex items-center gap-2 px-6 py-2.5 rounded-full glass-surface text-sm font-bold"
          >
            <ChevronDown className="w-4 h-4" />
            <span>{loadingMore ? t('common.loading') : t('home.loadMore')}</span>
          </button>
        </div>
      )}
    </div>
  );
};
