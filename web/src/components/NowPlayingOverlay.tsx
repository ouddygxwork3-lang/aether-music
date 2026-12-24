import React, { useCallback, useEffect, useState } from 'react';
import {
  ChevronDown,
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Shuffle,
  Repeat,
  Repeat1,
  Heart,
  ListMusic,
  MessageSquareQuote,
  Sliders,
  Volume2,
  VolumeX,
  FolderPlus,
  Share2,
  Loader2,
  X,
  Waves,
} from 'lucide-react';
import { usePlayer, usePlayerTime } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { useSettings } from '../store/SettingsContext';
import { audioEngine } from '../audio/engine';
import { ArtworkSwirlCanvas } from '../visual/ArtworkSwirlCanvas';
import { ArtworkImage } from './ArtworkImage';
import { LyricsPanel } from './LyricsPanel';
import { QueuePanel } from './QueuePanel';
import { EqualizerPanel } from './EqualizerPanel';
import { formatDuration } from '../lib/format';
import { shareNativeOrWeb } from '../bridge/android';

type MobileTab = 'art' | 'lyrics' | 'queue';

export const NowPlayingOverlay: React.FC = () => {
  const {
    currentTrack,
    isPlaying,
    isBuffering,
    repeatMode,
    shuffle,
    volume,
    muted,
    activePalette,
    streamInfo,
    nowPlayingOpen,
    setNowPlayingOpen,
    eqModalOpen,
    setEqModalOpen,
    togglePlayPause,
    nextTrack,
    prevTrack,
    seek,
    setVolume,
    toggleMute,
    cycleRepeat,
    toggleShuffle,
  } = usePlayer();
  const { currentTime, duration } = usePlayerTime();
  const { isLiked, toggleLike, openPlaylistPicker, showToast } = useLibrary();
  const { settings, t } = useSettings();

  const [mobileTab, setMobileTab] = useState<MobileTab>('art');
  const [desktopRightTab, setDesktopRightTab] = useState<'lyrics' | 'queue'>('lyrics');
  const [isDesktopViewport, setIsDesktopViewport] = useState<boolean>(() =>
    typeof window !== 'undefined' ? window.matchMedia('(min-width: 1024px)').matches : true
  );

  useEffect(() => {
    const mq = window.matchMedia('(min-width: 1024px)');
    const onChange = (e: MediaQueryListEvent) => setIsDesktopViewport(e.matches);
    setIsDesktopViewport(mq.matches);
    mq.addEventListener('change', onChange);
    return () => mq.removeEventListener('change', onChange);
  }, []);

  const getEnergy = useCallback(() => {
    const bands = audioEngine.getBandEnergies();
    return Math.min(1, (bands[0] * 0.45 + bands[1] * 0.35 + bands[4] * 0.4));
  }, []);

  if (!nowPlayingOpen || !currentTrack) return null;

  const liked = isLiked(currentTrack.videoId);
  const totalDur = duration > 0 ? duration : currentTrack.durationMs / 1000;
  const pct = totalDur > 0 ? Math.min(100, (currentTime / totalDur) * 100) : 0;

  const codecLabel = (() => {
    if (currentTrack.format) {
      return currentTrack.bitrateKbps
        ? `${currentTrack.format} · ${currentTrack.bitrateKbps} kbps`
        : currentTrack.format;
    }
    if (streamInfo) {
      const codec = streamInfo.mimeType.includes('webm')
        ? 'OPUS'
        : streamInfo.mimeType.includes('mp4')
          ? 'AAC'
          : 'AUDIO';
      return `${codec} · ${streamInfo.bitrateKbps || 128} kbps`;
    }
    return currentTrack.source === 'local' ? 'LOCAL LOSSLESS' : 'HI-RES STREAM';
  })();

  const handleShare = async () => {
    const shareUrl =
      currentTrack.source === 'youtube'
        ? `https://music.youtube.com/watch?v=${currentTrack.videoId}`
        : window.location.href;
    const ok = await shareNativeOrWeb(currentTrack.title, currentTrack.artist, shareUrl);
    if (ok) showToast(t('download.copied'), 'success');
  };

  return (
    <div className="fixed inset-0 z-[70] flex flex-col text-white overflow-hidden select-none">
      {/* 100% Open-Source WebGL2 Animated Artwork Swirl Backdrop (§6.2) */}
      <div className="absolute inset-0 -z-10">
        <ArtworkSwirlCanvas
          palette={activePalette}
          darkMode={true}
          reduceMotion={settings.reduceMotion}
          getAudioEnergy={getEnergy}
        />
      </div>

      {/* Top Bar */}
      <header className="relative z-10 flex items-center justify-between px-5 sm:px-8 pt-5 pb-3">
        <button
          type="button"
          onClick={() => setNowPlayingOpen(false)}
          className="w-10 h-10 rounded-full bg-white/12 hover:bg-white/22 backdrop-blur-xl flex items-center justify-center press-glyph"
          aria-label="Minimize Now Playing"
        >
          <ChevronDown className="w-5 h-5" />
        </button>

        {/* Mobile Segmented Switcher */}
        <div className="flex lg:hidden items-center p-1 rounded-full bg-black/30 backdrop-blur-xl border border-white/12">
          {(['art', 'lyrics', 'queue'] as const).map((tab) => (
            <button
              key={tab}
              type="button"
              onClick={() => setMobileTab(tab)}
              className={`px-3.5 py-1 rounded-full text-xs font-bold transition-all ${
                mobileTab === tab ? 'bg-white/22 text-white' : 'text-white/65'
              }`}
            >
              {tab === 'art'
                ? t('player.nowPlaying')
                : tab === 'lyrics'
                  ? t('player.lyrics')
                  : t('player.queue')}
            </button>
          ))}
        </div>

        {/* Desktop Title Pill */}
        <div className="hidden lg:flex items-center gap-2 px-4 py-1.5 rounded-full bg-white/10 backdrop-blur-xl border border-white/12 text-xs font-semibold">
          <span>{t('player.nowPlaying')}</span>
          <span className="opacity-40">•</span>
          <span style={{ color: activePalette.playerTextTint }}>{codecLabel}</span>
          {settings.crossfadeSeconds > 0 && (
            <>
              <span className="opacity-40">•</span>
              <span className="inline-flex items-center gap-1 text-[#30D158]">
                <Waves className="w-3.5 h-3.5" />
                Automix {settings.crossfadeSeconds}s
              </span>
            </>
          )}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => openPlaylistPicker(currentTrack)}
            className="w-10 h-10 rounded-full bg-white/12 hover:bg-white/22 backdrop-blur-xl flex items-center justify-center press-glyph"
            aria-label={t('player.addToPlaylist')}
          >
            <FolderPlus className="w-4 h-4" />
          </button>
          <button
            type="button"
            onClick={() => void handleShare()}
            className="w-10 h-10 rounded-full bg-white/12 hover:bg-white/22 backdrop-blur-xl flex items-center justify-center press-glyph"
            aria-label="Share track"
          >
            <Share2 className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Main Content Stage */}
      <div className="relative z-10 flex-1 min-h-0 max-w-7xl w-full mx-auto px-6 sm:px-10 pb-6 grid grid-cols-1 lg:grid-cols-12 gap-8 items-center">
        {/* Left Column: Artwork + Track Info + Scrubber + Transport */}
        <div
          className={`lg:col-span-5 flex flex-col justify-center gap-6 h-full max-w-md mx-auto w-full ${
            mobileTab !== 'art' ? 'hidden lg:flex' : 'flex'
          }`}
        >
          {/* Floating Album Art with Spring Play/Pause Scale */}
          <div className="flex items-center justify-center py-2">
            <div
              className="relative w-full max-w-[340px] aspect-square transition-transform duration-500"
              style={{
                transitionTimingFunction: 'cubic-bezier(0.22, 1, 0.36, 1)',
                transform: isPlaying ? 'scale(1)' : 'scale(0.88)',
                boxShadow: isPlaying
                  ? '0 32px 72px rgba(0, 0, 0, 0.58)'
                  : '0 16px 36px rgba(0, 0, 0, 0.42)',
                borderRadius: '24px',
              }}
            >
              <ArtworkImage
                src={currentTrack.thumbnailUrl}
                alt={currentTrack.title}
                sizeHint={720}
                rounded="lg"
                priority
                className="w-full h-full rounded-[24px]"
              />
              {/* OKLCH Lifted Rim Glow */}
              <div
                className="pointer-events-none absolute inset-0 rounded-[24px]"
                style={{
                  boxShadow: `inset 0 1px 1px ${activePalette.rim.topLeft}66, inset 0 -1px 1px ${activePalette.rim.bottomRight}44`,
                }}
              />
            </div>
          </div>

          {/* Track Metadata + Like + Codec Pill */}
          <div className="flex items-start justify-between gap-4">
            <div className="min-w-0">
              <h1 className="text-2xl sm:text-[26px] font-extrabold tracking-[-0.02em] leading-tight truncate">
                {currentTrack.title}
              </h1>
              <p
                className="text-base font-medium truncate mt-0.5"
                style={{ color: activePalette.playerTextTint }}
              >
                {currentTrack.artist}
              </p>
              <div className="flex lg:hidden items-center gap-2 mt-2">
                <span className="text-[11px] font-bold px-2.5 py-0.5 rounded-full bg-white/14 backdrop-blur-md">
                  {codecLabel}
                </span>
              </div>
            </div>

            <button
              type="button"
              onClick={() => void toggleLike(currentTrack)}
              className={`w-11 h-11 rounded-full flex items-center justify-center shrink-0 press-glyph transition-colors ${
                liked ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow-lg' : 'bg-white/12 hover:bg-white/22'
              }`}
              aria-label="Toggle Like"
            >
              <Heart className={`w-5 h-5 ${liked ? 'fill-current' : ''}`} />
            </button>
          </div>

          {/* Interactive Scrubber */}
          <div className="space-y-1.5">
            <div className="relative flex items-center">
              <div className="w-full h-1.5 rounded-full bg-white/20 overflow-hidden">
                <div
                  className="h-full bg-white rounded-full transition-all duration-100"
                  style={{ width: `${pct}%` }}
                />
              </div>
              <input
                type="range"
                min={0}
                max={totalDur || 1}
                step={0.25}
                value={Math.min(currentTime, totalDur || 1)}
                onChange={(e) => seek(parseFloat(e.target.value))}
                aria-label="Seek position"
                className="absolute inset-0 w-full opacity-0 cursor-pointer"
              />
            </div>
            <div className="flex items-center justify-between text-xs font-mono tabular-nums opacity-70">
              <span>{formatDuration(currentTime, true)}</span>
              <span>-{formatDuration(Math.max(0, totalDur - currentTime), true)}</span>
            </div>
          </div>

          {/* Main Transport Controls */}
          <div className="flex items-center justify-between">
            <button
              type="button"
              onClick={toggleShuffle}
              className={`p-2.5 rounded-full press-glyph ${
                shuffle ? 'text-[var(--accent)] bg-white/14' : 'opacity-65 hover:opacity-100'
              }`}
              aria-label="Shuffle"
            >
              <Shuffle className="w-5 h-5" />
            </button>

            <button
              type="button"
              onClick={() => void prevTrack()}
              className="p-3 rounded-full hover:bg-white/12 press-glyph"
              aria-label="Previous"
            >
              <SkipBack className="w-7 h-7 fill-current" />
            </button>

            <button
              type="button"
              onClick={() => void togglePlayPause()}
              className="w-16 h-16 rounded-full bg-white text-black flex items-center justify-center shadow-2xl hover:scale-105 press-glyph transition-transform"
              aria-label={isPlaying ? 'Pause' : 'Play'}
            >
              {isBuffering ? (
                <Loader2 className="w-7 h-7 animate-spin" />
              ) : isPlaying ? (
                <Pause className="w-7 h-7 fill-current" />
              ) : (
                <Play className="w-7 h-7 fill-current ml-1" />
              )}
            </button>

            <button
              type="button"
              onClick={() => void nextTrack()}
              className="p-3 rounded-full hover:bg-white/12 press-glyph"
              aria-label="Next"
            >
              <SkipForward className="w-7 h-7 fill-current" />
            </button>

            <button
              type="button"
              onClick={cycleRepeat}
              className={`p-2.5 rounded-full press-glyph ${
                repeatMode !== 'off'
                  ? 'text-[var(--accent)] bg-white/14'
                  : 'opacity-65 hover:opacity-100'
              }`}
              aria-label="Repeat"
            >
              {repeatMode === 'one' ? (
                <Repeat1 className="w-5 h-5" />
              ) : (
                <Repeat className="w-5 h-5" />
              )}
            </button>
          </div>

          {/* Bottom Volume + EQ/DSP Quick Pill */}
          <div className="flex items-center gap-3 pt-1">
            <button
              type="button"
              onClick={toggleMute}
              className="p-2 rounded-full hover:bg-white/12 opacity-80"
              aria-label="Mute"
            >
              {muted || volume === 0 ? (
                <VolumeX className="w-4 h-4" />
              ) : (
                <Volume2 className="w-4 h-4" />
              )}
            </button>
            <input
              type="range"
              min={0}
              max={1}
              step={0.02}
              value={muted ? 0 : volume}
              onChange={(e) => setVolume(parseFloat(e.target.value))}
              aria-label="Volume"
              className="flex-1 aether-slider"
            />
            <button
              type="button"
              onClick={() => setEqModalOpen(true)}
              className={`inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full text-xs font-bold backdrop-blur-xl transition-colors press-card ${
                settings.eqEnabled
                  ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                  : 'bg-white/12 hover:bg-white/22'
              }`}
            >
              <Sliders className="w-3.5 h-3.5" />
              <span>DSP / EQ</span>
            </button>
          </div>
        </div>

        {/* Right Column (Desktop always visible; Mobile visible on Lyrics/Queue tabs) */}
        <div
          className={`lg:col-span-7 h-full min-h-0 flex flex-col rounded-[28px] bg-black/22 backdrop-blur-2xl border border-white/12 p-5 sm:p-6 ${
            mobileTab === 'art' ? 'hidden lg:flex' : 'flex'
          }`}
        >
          {/* Desktop switcher */}
          <div className="hidden lg:flex items-center justify-between mb-4">
            <div className="inline-flex p-1 rounded-full bg-white/10">
              <button
                type="button"
                onClick={() => setDesktopRightTab('lyrics')}
                className={`inline-flex items-center gap-1.5 px-4 py-1.5 rounded-full text-xs font-bold transition-all ${
                  desktopRightTab === 'lyrics' ? 'bg-white/20 text-white shadow' : 'text-white/65'
                }`}
              >
                <MessageSquareQuote className="w-3.5 h-3.5" />
                <span>{t('player.lyrics')}</span>
              </button>
              <button
                type="button"
                onClick={() => setDesktopRightTab('queue')}
                className={`inline-flex items-center gap-1.5 px-4 py-1.5 rounded-full text-xs font-bold transition-all ${
                  desktopRightTab === 'queue' ? 'bg-white/20 text-white shadow' : 'text-white/65'
                }`}
              >
                <ListMusic className="w-3.5 h-3.5" />
                <span>{t('player.queue')}</span>
              </button>
            </div>
          </div>

          <div className="flex-1 min-h-0">
            {/* Mount only the active viewport panel to prevent duplicate /api/lyrics fetches */}
            {isDesktopViewport ? (
              desktopRightTab === 'lyrics' ? (
                <LyricsPanel immersive />
              ) : (
                <QueuePanel />
              )
            ) : mobileTab === 'lyrics' ? (
              <LyricsPanel immersive />
            ) : mobileTab === 'queue' ? (
              <QueuePanel />
            ) : null}
          </div>
        </div>
      </div>

      {/* DSP / 10-Band EQ Modal inside Now Playing */}
      {eqModalOpen && (
        <div
          className="fixed inset-0 z-[85] flex items-center justify-center p-4 bg-black/70 backdrop-blur-md"
          onClick={() => setEqModalOpen(false)}
        >
          <div
            className="w-full max-w-4xl max-h-[88vh] overflow-y-auto rounded-[28px] glass-elevated text-[var(--text-primary)] p-5 sm:p-6"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between pb-4 mb-4 border-b border-[var(--border-subtle)]">
              <h2 className="text-xl font-extrabold flex items-center gap-2">
                <Sliders className="w-5 h-5 text-[var(--accent)]" />
                {t('eq.title')} & Audio DSP
              </h2>
              <button
                type="button"
                onClick={() => setEqModalOpen(false)}
                className="p-2 rounded-full hover:bg-[var(--glass-pill-active)]"
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            <EqualizerPanel />
          </div>
        </div>
      )}
    </div>
  );
};
