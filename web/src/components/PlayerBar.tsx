import React, { useRef, useState } from 'react';
import {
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
  Maximize2,
  Loader2,
  Waves,
} from 'lucide-react';
import { usePlayer, usePlayerTime } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { useSettings } from '../store/SettingsContext';
import { ArtworkImage } from './ArtworkImage';
import { formatDuration } from '../lib/format';

export const PlayerBar: React.FC = () => {
  const {
    currentTrack,
    isPlaying,
    isBuffering,
    repeatMode,
    shuffle,
    volume,
    muted,
    sidePanel,
    setSidePanel,
    setNowPlayingOpen,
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
  const { isLiked, toggleLike } = useLibrary();
  const { settings, t } = useSettings();

  // Mobile MiniPlayer horizontal swipe-to-skip with jelly-squish rubber-band physics (§1.1)
  const touchStartRef = useRef<{ x: number; y: number } | null>(null);
  const [swipeDx, setSwipeDx] = useState(0);

  if (!currentTrack) return null;

  const liked = isLiked(currentTrack.videoId);
  const totalDur = duration > 0 ? duration : currentTrack.durationMs / 1000;
  const pct = totalDur > 0 ? Math.min(100, (currentTime / totalDur) * 100) : 0;

  // Rubber-band tanh squish transform for mobile MiniPlayer
  const normSwipe = Math.tanh(swipeDx / 95);
  const scaleX = 1 + Math.abs(normSwipe) * 0.08;
  const scaleY = 1 - Math.abs(normSwipe) * 0.06;

  return (
    <>
      {/* DESKTOP / TABLET FLOATING LIQUID GLASS PLAYER DOCK */}
      <div className="hidden lg:block fixed bottom-4 left-[264px] right-4 z-40 pointer-events-none">
        <div className="pointer-events-auto max-w-[1440px] mx-auto rounded-[24px] glass-elevated px-4 py-2.5 flex items-center gap-4">
          {/* Left: Artwork + Track Meta + Like */}
          <div className="flex items-center gap-3 w-[30%] min-w-0">
            <button
              type="button"
              onClick={() => setNowPlayingOpen(true)}
              className="group relative shrink-0 press-card"
              aria-label="Open Now Playing"
            >
              <ArtworkImage
                src={currentTrack.thumbnailUrl}
                alt={currentTrack.title}
                sizeHint={160}
                rounded="sm"
                className="w-13 h-13 shadow-md"
              />
              <div className="absolute inset-0 rounded-[12px] bg-black/45 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
                <Maximize2 className="w-4 h-4 text-white" />
              </div>
            </button>

            <div className="min-w-0 flex-1">
              <button
                type="button"
                onClick={() => setNowPlayingOpen(true)}
                className="block w-full text-left font-bold text-sm truncate hover:underline"
              >
                {currentTrack.title}
              </button>
              <p className="text-xs text-[var(--text-secondary)] truncate">
                {currentTrack.artist}
              </p>
            </div>

            <button
              type="button"
              onClick={() => void toggleLike(currentTrack)}
              className={`p-2 rounded-full press-glyph shrink-0 ${
                liked ? 'text-[var(--accent)]' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
              aria-label="Like track"
            >
              <Heart className={`w-4 h-4 ${liked ? 'fill-current' : ''}`} />
            </button>
          </div>

          {/* Center: Transport + Scrubber */}
          <div className="flex-1 flex flex-col items-center gap-1 max-w-xl">
            <div className="flex items-center gap-3">
              <button
                type="button"
                onClick={toggleShuffle}
                className={`p-1.5 rounded-full press-glyph ${
                  shuffle ? 'text-[var(--accent)]' : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
                aria-label="Shuffle"
              >
                <Shuffle className="w-4 h-4" />
              </button>

              <button
                type="button"
                onClick={() => void prevTrack()}
                className="p-1.5 rounded-full text-[var(--text-primary)] hover:bg-[var(--glass-pill-active)] press-glyph"
                aria-label="Previous"
              >
                <SkipBack className="w-4 h-4 fill-current" />
              </button>

              <button
                type="button"
                onClick={() => void togglePlayPause()}
                className="w-10 h-10 rounded-full bg-[var(--text-primary)] text-[var(--bg-canvas)] flex items-center justify-center shadow-md hover:scale-105 press-glyph transition-transform"
                aria-label={isPlaying ? 'Pause' : 'Play'}
              >
                {isBuffering ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : isPlaying ? (
                  <Pause className="w-4 h-4 fill-current" />
                ) : (
                  <Play className="w-4 h-4 fill-current ml-0.5" />
                )}
              </button>

              <button
                type="button"
                onClick={() => void nextTrack()}
                className="p-1.5 rounded-full text-[var(--text-primary)] hover:bg-[var(--glass-pill-active)] press-glyph"
                aria-label="Next"
              >
                <SkipForward className="w-4 h-4 fill-current" />
              </button>

              <button
                type="button"
                onClick={cycleRepeat}
                className={`p-1.5 rounded-full press-glyph ${
                  repeatMode !== 'off'
                    ? 'text-[var(--accent)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
                aria-label="Repeat"
              >
                {repeatMode === 'one' ? (
                  <Repeat1 className="w-4 h-4" />
                ) : (
                  <Repeat className="w-4 h-4" />
                )}
              </button>
            </div>

            <div className="w-full flex items-center gap-2.5">
              <span className="text-[11px] font-mono tabular-nums text-[var(--text-muted)] w-9 text-right">
                {formatDuration(currentTime, true)}
              </span>
              <div className="relative flex-1 h-1.5 rounded-full bg-[var(--bg-surface-3)] overflow-hidden group">
                <div
                  className="h-full bg-[var(--accent)] rounded-full"
                  style={{ width: `${pct}%` }}
                />
                <input
                  type="range"
                  min={0}
                  max={totalDur || 1}
                  step={0.25}
                  value={Math.min(currentTime, totalDur || 1)}
                  onChange={(e) => seek(parseFloat(e.target.value))}
                  aria-label="Seek"
                  className="absolute inset-0 w-full opacity-0 cursor-pointer"
                />
              </div>
              <span className="text-[11px] font-mono tabular-nums text-[var(--text-muted)] w-9">
                {formatDuration(totalDur, true)}
              </span>
            </div>
          </div>

          {/* Right: Automix indicator, Lyrics, Queue, EQ, Volume, Fullscreen */}
          <div className="flex items-center justify-end gap-1.5 w-[30%]">
            {settings.crossfadeSeconds > 0 && (
              <span
                title={`${t('player.automixActive')} ${settings.crossfadeSeconds}s`}
                className="hidden xl:inline-flex items-center gap-1 px-2 py-1 rounded-full bg-[var(--accent-soft)] text-[var(--accent)] text-[10px] font-bold"
              >
                <Waves className="w-3 h-3" />
                {settings.crossfadeSeconds}s
              </span>
            )}

            <button
              type="button"
              onClick={() => setSidePanel(sidePanel === 'lyrics' ? 'closed' : 'lyrics')}
              className={`p-2 rounded-full transition-colors ${
                sidePanel === 'lyrics'
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--glass-pill-active)]'
              }`}
              title={t('player.lyrics')}
            >
              <MessageSquareQuote className="w-4 h-4" />
            </button>

            <button
              type="button"
              onClick={() => setSidePanel(sidePanel === 'queue' ? 'closed' : 'queue')}
              className={`p-2 rounded-full transition-colors ${
                sidePanel === 'queue'
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--glass-pill-active)]'
              }`}
              title={t('player.queue')}
            >
              <ListMusic className="w-4 h-4" />
            </button>

            <button
              type="button"
              onClick={() => setEqModalOpen(true)}
              className={`p-2 rounded-full transition-colors ${
                settings.eqEnabled
                  ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--glass-pill-active)]'
              }`}
              title={t('eq.title')}
            >
              <Sliders className="w-4 h-4" />
            </button>

            <div className="hidden xl:flex items-center gap-1.5 w-24 pl-1">
              <button
                type="button"
                onClick={toggleMute}
                className="p-1 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                aria-label="Toggle mute"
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
                className="w-full aether-slider"
              />
            </div>

            <button
              type="button"
              onClick={() => setNowPlayingOpen(true)}
              className="p-2 rounded-full text-[var(--text-secondary)] hover:bg-[var(--glass-pill-active)] hover:text-[var(--text-primary)]"
              title={t('player.nowPlaying')}
            >
              <Maximize2 className="w-4 h-4" />
            </button>
          </div>
        </div>
      </div>

      {/* MOBILE / ANDROID FLOATING MORPHING MINIPLAYER PILL */}
      <div className="lg:hidden fixed left-3 right-3 bottom-[84px] z-40">
        <div
          onClick={() => setNowPlayingOpen(true)}
          onTouchStart={(e) => {
            const touch = e.touches[0];
            touchStartRef.current = { x: touch.clientX, y: touch.clientY };
          }}
          onTouchMove={(e) => {
            if (!touchStartRef.current) return;
            const touch = e.touches[0];
            const dx = touch.clientX - touchStartRef.current.x;
            const dy = touch.clientY - touchStartRef.current.y;
            if (Math.abs(dx) > Math.abs(dy)) {
              setSwipeDx(dx);
            }
          }}
          onTouchEnd={(e) => {
            if (!touchStartRef.current) return;
            const touch = e.changedTouches[0];
            const dx = touch.clientX - touchStartRef.current.x;
            const dy = touch.clientY - touchStartRef.current.y;
            touchStartRef.current = null;
            setSwipeDx(0);
            if (dy < -55 && Math.abs(dy) > Math.abs(dx)) {
              setNowPlayingOpen(true);
            } else if (dx < -72) {
              void nextTrack();
            } else if (dx > 72) {
              void prevTrack();
            }
          }}
          style={{
            transform: `translateX(${normSwipe * 28}px) scaleX(${scaleX}) scaleY(${scaleY})`,
            transition: swipeDx === 0 ? 'transform 320ms cubic-bezier(0.22, 1, 0.36, 1)' : 'none',
          }}
          className="relative overflow-hidden rounded-full glass-elevated px-2.5 py-2 flex items-center gap-3 cursor-pointer shadow-2xl"
        >
          <ArtworkImage
            src={currentTrack.thumbnailUrl}
            alt={currentTrack.title}
            sizeHint={160}
            rounded="full"
            className="w-11 h-11 shrink-0"
          />

          <div className="min-w-0 flex-1">
            <p className="font-bold text-sm truncate leading-tight">{currentTrack.title}</p>
            <p className="text-xs text-[var(--text-secondary)] truncate">{currentTrack.artist}</p>
          </div>

          <div
            className="flex items-center gap-1 pr-1 shrink-0"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={() => void togglePlayPause()}
              className="w-10 h-10 rounded-full bg-[var(--text-primary)] text-[var(--bg-canvas)] flex items-center justify-center press-glyph"
              aria-label={isPlaying ? 'Pause' : 'Play'}
            >
              {isBuffering ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : isPlaying ? (
                <Pause className="w-4 h-4 fill-current" />
              ) : (
                <Play className="w-4 h-4 fill-current ml-0.5" />
              )}
            </button>
            <button
              type="button"
              onClick={() => void nextTrack()}
              className="w-9 h-9 rounded-full hover:bg-[var(--glass-pill-active)] flex items-center justify-center press-glyph"
              aria-label="Next"
            >
              <SkipForward className="w-4 h-4 fill-current" />
            </button>
          </div>

          {/* Glowing hairline progress bar */}
          <div className="absolute bottom-0 left-5 right-5 h-[2.5px] bg-white/10 rounded-full overflow-hidden">
            <div
              className="h-full bg-[var(--accent)] rounded-full"
              style={{ width: `${pct}%` }}
            />
          </div>
        </div>
      </div>
    </>
  );
};
