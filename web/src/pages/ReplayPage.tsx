import React, { useEffect, useState } from 'react';
import {
  Sparkles,
  Play,
  Download,
  Flame,
  Clock,
  Disc,
  Users,
  ChevronLeft,
  ChevronRight,
  X,
} from 'lucide-react';
import { api, artworkProxyUrl } from '../api/client';
import type { ReplayResponse } from '../types/api';
import { useSettings } from '../store/SettingsContext';
import { usePlayer } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { ArtworkImage } from '../components/ArtworkImage';
import { formatMinutes, formatUtcHour } from '../lib/format';
import { saveFile } from '../lib/saveFile';

type Period = 'all' | 'year' | 'month';

export const ReplayPage: React.FC = () => {
  const { settings, t } = useSettings();
  const { playTrack } = usePlayer();
  const { showToast } = useLibrary();

  const [period, setPeriod] = useState<Period>('all');
  const [data, setData] = useState<ReplayResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [storyOpen, setStoryOpen] = useState(false);
  const [slide, setSlide] = useState(0);

  useEffect(() => {
    setLoading(true);
    void api
      .getReplay(period)
      .then((res) => setData(res))
      .catch(() => setData(null))
      .finally(() => setLoading(false));
  }, [period]);

  const exportPosterPng = async () => {
    if (!data) return;
    const canvas = document.createElement('canvas');
    canvas.width = 1080;
    canvas.height = 1920;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    // Deep Celadon Aurora + vibrant accent mesh backdrop
    const grad = ctx.createLinearGradient(0, 0, 1080, 1920);
    grad.addColorStop(0, '#061416');
    grad.addColorStop(0.45, '#081C1F');
    grad.addColorStop(1, '#0B2426');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, 1080, 1920);

    const glow1 = ctx.createRadialGradient(220, 320, 40, 220, 320, 620);
    glow1.addColorStop(0, 'rgba(14, 224, 194, 0.45)');
    glow1.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = glow1;
    ctx.fillRect(0, 0, 1080, 1920);

    const glow2 = ctx.createRadialGradient(880, 1400, 40, 880, 1400, 620);
    glow2.addColorStop(0, 'rgba(255, 200, 87, 0.35)');
    glow2.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = glow2;
    ctx.fillRect(0, 0, 1080, 1920);

    // Header
    ctx.fillStyle = '#0EE0C2';
    ctx.font = '800 34px "Plus Jakarta Sans Variable", sans-serif';
    ctx.fillText('RINOTO REPLAY', 88, 140);

    ctx.fillStyle = '#FFFFFF';
    ctx.font = '800 108px "Plus Jakarta Sans Variable", sans-serif';
    ctx.fillText(formatMinutes(data.totalListeningMs), 88, 280);
    ctx.fillStyle = 'rgba(255,255,255,0.7)';
    ctx.font = '600 38px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
    ctx.fillText(`${t('replay.totalMinutes')} · ${data.totalPlays} plays · ${data.streakDays}d streak`, 88, 344);

    // Top Track Artwork Hero
    const top1 = data.topTracks[0];
    if (top1?.track.thumbnailUrl) {
      const url = artworkProxyUrl(top1.track.thumbnailUrl, 480);
      if (url) {
        await new Promise<void>((resolve) => {
          const img = new Image();
          img.crossOrigin = 'anonymous';
          img.onload = () => {
            ctx.save();
            ctx.beginPath();
            ctx.roundRect(88, 420, 320, 320, 44);
            ctx.clip();
            ctx.drawImage(img, 88, 420, 320, 320);
            ctx.restore();
            resolve();
          };
          img.onerror = () => resolve();
          img.src = url;
        });
      }
      ctx.fillStyle = 'rgba(255,255,255,0.6)';
      ctx.font = '700 28px "Plus Jakarta Sans Variable", sans-serif';
      ctx.fillText('#1 TOP TRACK', 448, 490);
      ctx.fillStyle = '#FFFFFF';
      ctx.font = '800 48px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
      ctx.fillText(top1.track.title.slice(0, 22), 448, 562);
      ctx.fillStyle = 'rgba(255,255,255,0.78)';
      ctx.font = '600 34px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
      ctx.fillText(top1.track.artist.slice(0, 28), 448, 620);
      ctx.fillStyle = '#0EE0C2';
      ctx.font = '700 30px "Plus Jakarta Sans Variable", sans-serif';
      ctx.fillText(`${top1.playCount} plays`, 448, 682);
    }

    // Top 5 Tracks Card
    ctx.fillStyle = 'rgba(255,255,255,0.08)';
    ctx.beginPath();
    ctx.roundRect(88, 810, 904, 490, 42);
    ctx.fill();
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '800 34px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
    ctx.fillText(t('replay.topTracks'), 136, 880);
    data.topTracks.slice(0, 5).forEach((item, idx) => {
      const y = 960 + idx * 72;
      ctx.fillStyle = '#0EE0C2';
      ctx.font = '800 32px "Plus Jakarta Sans Variable", sans-serif';
      ctx.fillText(`${idx + 1}`, 136, y);
      ctx.fillStyle = '#FFFFFF';
      ctx.font = '700 32px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
      ctx.fillText(item.track.title.slice(0, 34), 196, y);
      ctx.fillStyle = 'rgba(255,255,255,0.6)';
      ctx.font = '500 26px "Plus Jakarta Sans Variable", sans-serif';
      ctx.fillText(`${item.playCount}×`, 870, y);
    });

    // Top Artists Card
    ctx.fillStyle = 'rgba(255,255,255,0.08)';
    ctx.beginPath();
    ctx.roundRect(88, 1340, 904, 380, 42);
    ctx.fill();
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '800 34px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
    ctx.fillText(t('replay.topArtists'), 136, 1410);
    data.topArtists.slice(0, 4).forEach((a, idx) => {
      const y = 1485 + idx * 62;
      ctx.fillStyle = '#FFC857';
      ctx.font = '800 30px "Plus Jakarta Sans Variable", sans-serif';
      ctx.fillText(`${idx + 1}`, 136, y);
      ctx.fillStyle = '#FFFFFF';
      ctx.font = '700 30px "Plus Jakarta Sans Variable", "Noto Sans Thai Variable", sans-serif';
      ctx.fillText(a.artist.slice(0, 36), 196, y);
      ctx.fillStyle = 'rgba(255,255,255,0.6)';
      ctx.font = '500 26px "Plus Jakarta Sans Variable", sans-serif';
      ctx.fillText(`${a.playCount}×`, 870, y);
    });

    ctx.fillStyle = 'rgba(255,255,255,0.55)';
    ctx.font = '600 26px "Plus Jakarta Sans Variable", sans-serif';
    ctx.fillText('100% On-Device Private Insights · Rinoto', 88, 1840);

    const blob = await new Promise<Blob | null>((r) => canvas.toBlob(r, 'image/png', 1));
    if (!blob) return;
    await saveFile(blob, `Rinoto-Replay-${period}.png`, 'replay.sharePoster', (key, tone) =>
      showToast(t(key), tone)
    );
  };

  const totalSlides = 5;

  return (
    <div className="space-y-7 pb-8">
      {/* Header + Period Selector */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-xs font-bold uppercase tracking-[0.1em] text-[var(--accent)] mb-1">
            100% On-Device SQLite Analytics
          </p>
          <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em] flex items-center gap-3">
            <Sparkles className="w-8 h-8 text-[var(--accent)]" />
            {t('replay.title')}
          </h1>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex p-1 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)]">
            {(['all', 'year', 'month'] as const).map((p) => (
              <button
                key={p}
                type="button"
                onClick={() => setPeriod(p)}
                className={`px-3.5 py-1.5 rounded-full text-xs font-bold transition-all ${
                  period === p
                    ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                    : 'text-[var(--text-secondary)]'
                }`}
              >
                {t(`replay.period.${p}`)}
              </button>
            ))}
          </div>

          {data && data.totalPlays > 0 && (
            <>
              <button
                type="button"
                onClick={() => {
                  setSlide(0);
                  setStoryOpen(true);
                }}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold shadow-lg press-card"
              >
                <Play className="w-3.5 h-3.5 fill-current" />
                <span>{t('replay.startStory')}</span>
              </button>
              <button
                type="button"
                onClick={() => void exportPosterPng()}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs font-bold hover:bg-[var(--bg-surface-2)] press-card"
              >
                <Download className="w-3.5 h-3.5 text-[var(--accent)]" />
                <span>{t('replay.sharePoster')}</span>
              </button>
            </>
          )}
        </div>
      </div>

      {loading ? (
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-4 animate-pulse">
          {[1, 2, 3, 4].map((i) => (
            <div key={i} className="h-32 rounded-[22px] bg-[var(--bg-surface-2)]" />
          ))}
        </div>
      ) : !data || data.totalPlays === 0 ? (
        <div className="rounded-[26px] glass-surface p-12 text-center space-y-3">
          <Sparkles className="w-12 h-12 text-[var(--accent)] mx-auto opacity-80" />
          <p className="text-base font-bold">{t('replay.empty')}</p>
        </div>
      ) : (
        <>
          {/* KPI Glass Cards */}
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
            <div className="rounded-[22px] glass-surface p-5 space-y-1">
              <Clock className="w-5 h-5 text-[var(--accent)] mb-2" />
              <p className="text-3xl font-extrabold tabular-nums">
                {formatMinutes(data.totalListeningMs)}
              </p>
              <p className="text-xs font-semibold text-[var(--text-secondary)]">
                {t('replay.totalMinutes')}
              </p>
            </div>
            <div className="rounded-[22px] glass-surface p-5 space-y-1">
              <Flame className="w-5 h-5 text-[#FF9F0A] mb-2" />
              <p className="text-3xl font-extrabold tabular-nums">{data.streakDays}</p>
              <p className="text-xs font-semibold text-[var(--text-secondary)]">
                {t('replay.streak')}
              </p>
            </div>
            <div className="rounded-[22px] glass-surface p-5 space-y-1">
              <Disc className="w-5 h-5 text-[#FFC857] mb-2" />
              <p className="text-3xl font-extrabold tabular-nums">{data.uniqueTracks}</p>
              <p className="text-xs font-semibold text-[var(--text-secondary)]">
                {t('replay.uniqueTracks')}
              </p>
            </div>
            <div className="rounded-[22px] glass-surface p-5 space-y-1">
              <Users className="w-5 h-5 text-[#30D158] mb-2" />
              <p className="text-3xl font-extrabold tabular-nums">{data.uniqueArtists}</p>
              <p className="text-xs font-semibold text-[var(--text-secondary)]">
                {t('replay.uniqueArtists')}
              </p>
            </div>
          </div>

          {data.topHour !== undefined && (
            <p className="flex items-center gap-2 text-sm font-semibold text-[var(--text-secondary)]">
              <Clock className="w-4 h-4 text-[var(--accent)]" />
              {t('replay.topHour').replace('{time}', formatUtcHour(data.topHour, settings.language))}
            </p>
          )}

          {/* Top Tracks & Top Artists */}
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
            <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 space-y-3">
              <h2 className="text-lg font-bold">{t('replay.topTracks')}</h2>
              <div className="space-y-2">
                {data.topTracks.slice(0, 8).map((item, idx) => (
                  <button
                    key={item.track.videoId}
                    type="button"
                    onClick={() =>
                      void playTrack(
                        item.track,
                        data.topTracks.map((x) => x.track),
                        idx
                      )
                    }
                    className="w-full flex items-center gap-3 p-2 rounded-[14px] hover:bg-[var(--bg-surface-2)] text-left transition-colors"
                  >
                    <span className="w-6 text-center font-extrabold text-sm text-[var(--accent)] tabular-nums">
                      {idx + 1}
                    </span>
                    <ArtworkImage
                      src={item.track.thumbnailUrl}
                      alt={item.track.title}
                      sizeHint={160}
                      rounded="xs"
                      className="w-11 h-11"
                    />
                    <div className="min-w-0 flex-1">
                      <p className="font-semibold text-sm truncate">{item.track.title}</p>
                      <p className="text-xs text-[var(--text-secondary)] truncate">
                        {item.track.artist}
                      </p>
                    </div>
                    <span className="text-xs font-bold px-2.5 py-1 rounded-full bg-[var(--bg-surface-2)] tabular-nums">
                      {item.playCount}×
                    </span>
                  </button>
                ))}
              </div>
            </section>

            <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 space-y-3">
              <h2 className="text-lg font-bold">{t('replay.topArtists')}</h2>
              <div className="space-y-2.5">
                {data.topArtists.slice(0, 8).map((a, idx) => {
                  const maxPlays = Math.max(1, data.topArtists[0]?.playCount || 1);
                  return (
                    <div key={`${a.artist}-${idx}`} className="space-y-1.5 p-2">
                      <div className="flex items-center justify-between text-sm">
                        <span className="font-bold truncate">
                          <span className="text-[var(--accent)] mr-2">#{idx + 1}</span>
                          {a.artist}
                        </span>
                        <span className="text-xs font-mono text-[var(--text-secondary)]">
                          {a.playCount} plays · {formatMinutes(a.totalMs)}m
                        </span>
                      </div>
                      <div className="h-2 rounded-full bg-[var(--bg-surface-2)] overflow-hidden">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-[var(--accent)] to-[#FFC857]"
                          style={{ width: `${(a.playCount / maxPlays) * 100}%` }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
          </div>

          {/* Monthly Listening Rhythm */}
          {data.recentMonths.length > 0 && (
            <section className="rounded-[24px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 space-y-4">
              <h2 className="text-lg font-bold">{t('replay.monthly')}</h2>
              <div className="flex items-end gap-3 h-40 pt-4">
                {data.recentMonths.map((m) => {
                  const maxMs = Math.max(1, ...data.recentMonths.map((x) => x.listeningMs));
                  const hPct = Math.max(10, (m.listeningMs / maxMs) * 100);
                  return (
                    <div key={m.month} className="flex-1 flex flex-col items-center gap-2 h-full justify-end">
                      <span className="text-[11px] font-mono text-[var(--text-muted)]">
                        {formatMinutes(m.listeningMs)}m
                      </span>
                      <div
                        className="w-full max-w-[44px] rounded-t-[10px] bg-gradient-to-t from-[var(--accent)]/60 to-[var(--accent)] transition-all"
                        style={{ height: `${hPct}%` }}
                      />
                      <span className="text-[11px] font-semibold text-[var(--text-secondary)]">
                        {m.month.slice(5)}
                      </span>
                    </div>
                  );
                })}
              </div>
            </section>
          )}
        </>
      )}

      {/* INTERACTIVE ANIMATED REPLAY STORIES FULL-SCREEN DECK */}
      {storyOpen && data && (
        <div className="fixed inset-0 z-[90] bg-black/90 backdrop-blur-xl flex items-center justify-center p-4 text-white">
          <div className="relative w-full max-w-[420px] h-[740px] max-h-[90vh] rounded-[34px] overflow-hidden border border-white/15 shadow-2xl flex flex-col justify-between p-6 bg-gradient-to-br from-[#0B2C2D] via-[#061416] to-[#16211B]">
            {/* Progress Bars */}
            <div className="flex items-center gap-1.5 z-20">
              {Array.from({ length: totalSlides }).map((_, i) => (
                <div key={i} className="flex-1 h-1 rounded-full bg-white/25 overflow-hidden">
                  <div
                    className="h-full bg-white rounded-full transition-all duration-300"
                    style={{ width: i <= slide ? '100%' : '0%' }}
                  />
                </div>
              ))}
              <button
                type="button"
                onClick={() => setStoryOpen(false)}
                className="ml-2 p-1.5 rounded-full bg-white/15 hover:bg-white/25"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            {/* Slide Body */}
            <div className="relative z-10 flex-1 flex flex-col items-center justify-center text-center px-3 space-y-5">
              {slide === 0 && (
                <>
                  <span className="px-3.5 py-1 rounded-full bg-white/12 text-xs font-bold uppercase tracking-widest">
                    Rinoto Replay
                  </span>
                  <p className="text-7xl font-black tracking-tight tabular-nums">
                    {formatMinutes(data.totalListeningMs)}
                  </p>
                  <p className="text-xl font-bold text-white/85">{t('replay.totalMinutes')}</p>
                  <p className="text-sm text-white/65">
                    {data.totalPlays} plays · {data.streakDays} {t('replay.streak')}
                  </p>
                </>
              )}

              {slide === 1 && data.topTracks[0] && (
                <>
                  <span className="px-3.5 py-1 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold uppercase tracking-widest">
                    #1 {t('replay.topTracks')}
                  </span>
                  <ArtworkImage
                    src={data.topTracks[0].track.thumbnailUrl}
                    alt={data.topTracks[0].track.title}
                    sizeHint={480}
                    rounded="lg"
                    className="w-52 h-52 shadow-2xl"
                  />
                  <div>
                    <p className="text-2xl font-extrabold">{data.topTracks[0].track.title}</p>
                    <p className="text-base text-white/75 mt-1">{data.topTracks[0].track.artist}</p>
                    <p className="text-sm font-bold text-[var(--accent)] mt-2">
                      {data.topTracks[0].playCount} plays
                    </p>
                  </div>
                </>
              )}

              {slide === 2 && (
                <div className="w-full space-y-3 text-left">
                  <h3 className="text-2xl font-extrabold text-center mb-4">
                    {t('replay.topTracks')}
                  </h3>
                  {data.topTracks.slice(0, 5).map((item, idx) => (
                    <div
                      key={item.track.videoId}
                      className="flex items-center gap-3 p-2.5 rounded-[16px] bg-white/10 backdrop-blur-md"
                    >
                      <span className="w-6 font-black text-lg text-[var(--accent)]">
                        {idx + 1}
                      </span>
                      <ArtworkImage
                        src={item.track.thumbnailUrl}
                        alt={item.track.title}
                        sizeHint={160}
                        rounded="xs"
                        className="w-10 h-10"
                      />
                      <div className="min-w-0 flex-1">
                        <p className="font-bold text-sm truncate">{item.track.title}</p>
                        <p className="text-xs text-white/70 truncate">{item.track.artist}</p>
                      </div>
                      <span className="text-xs font-bold">{item.playCount}×</span>
                    </div>
                  ))}
                </div>
              )}

              {slide === 3 && (
                <div className="w-full space-y-3 text-left">
                  <h3 className="text-2xl font-extrabold text-center mb-4">
                    {t('replay.topArtists')}
                  </h3>
                  {data.topArtists.slice(0, 5).map((a, idx) => (
                    <div
                      key={a.artist}
                      className="flex items-center justify-between p-3.5 rounded-[16px] bg-white/10 backdrop-blur-md"
                    >
                      <span className="font-bold text-base truncate">
                        <span className="text-[#FFC857] mr-2.5">#{idx + 1}</span>
                        {a.artist}
                      </span>
                      <span className="text-xs font-bold text-white/75">{a.playCount} plays</span>
                    </div>
                  ))}
                </div>
              )}

              {slide === 4 && (
                <>
                  <Sparkles className="w-14 h-14 text-[var(--accent)]" />
                  <h3 className="text-3xl font-extrabold">Share Your Sound</h3>
                  <p className="text-sm text-white/75 max-w-xs">
                    Generate a crisp 1080×1920 Liquid Glass poster PNG right on your device.
                  </p>
                  <button
                    type="button"
                    onClick={() => void exportPosterPng()}
                    className="inline-flex items-center gap-2 px-6 py-3.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-bold text-sm shadow-xl press-card"
                  >
                    <Download className="w-4 h-4" />
                    <span>{t('replay.sharePoster')}</span>
                  </button>
                </>
              )}
            </div>

            {/* Slide Controls */}
            <div className="flex items-center justify-between z-20 pt-2">
              <button
                type="button"
                disabled={slide === 0}
                onClick={() => setSlide((s) => Math.max(0, s - 1))}
                className="p-2.5 rounded-full bg-white/12 hover:bg-white/22 disabled:opacity-25"
              >
                <ChevronLeft className="w-5 h-5" />
              </button>
              <span className="text-xs font-mono opacity-65">
                {slide + 1} / {totalSlides}
              </span>
              <button
                type="button"
                onClick={() =>
                  slide < totalSlides - 1 ? setSlide((s) => s + 1) : setStoryOpen(false)
                }
                className="p-2.5 rounded-full bg-white/12 hover:bg-white/22"
              >
                <ChevronRight className="w-5 h-5" />
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
