import React, { useState, useRef, useEffect } from 'react';
import {
  Heart,
  MoreHorizontal,
  Play,
  ListPlus,
  ListEnd,
  FolderPlus,
  Radio,
  Trash2,
} from 'lucide-react';
import type { Track } from '../types/api';
import { ArtworkImage } from './ArtworkImage';
import { formatDuration } from '../lib/format';
import { usePlayer } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { useSettings } from '../store/SettingsContext';

interface TrackRowProps {
  track: Track;
  index?: number;
  showIndex?: boolean;
  onPlay: () => void;
  onRemove?: () => void;
  removeLabel?: string;
  compact?: boolean;
  extraMeta?: string;
}

export const TrackRow: React.FC<TrackRowProps> = ({
  track,
  index,
  showIndex = false,
  onPlay,
  onRemove,
  removeLabel,
  compact = false,
  extraMeta,
}) => {
  const { currentTrack, isPlaying, playNextInQueue, addToQueue, startRadio } = usePlayer();
  const { isLiked, toggleLike, openPlaylistPicker } = useLibrary();
  const { t } = useSettings();
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const active = currentTrack?.videoId === track.videoId;
  const liked = isLiked(track.videoId);

  useEffect(() => {
    if (!menuOpen) return;
    const onDocClick = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener('mousedown', onDocClick);
    return () => document.removeEventListener('mousedown', onDocClick);
  }, [menuOpen]);

  const durationLabel =
    track.durationText || (track.durationMs > 0 ? formatDuration(track.durationMs) : '');

  return (
    <div
      onClick={onPlay}
      className={`group relative flex items-center gap-3 rounded-[14px] cursor-pointer select-none transition-colors ${
        compact ? 'px-2.5 py-2' : 'px-3 py-2.5'
      } ${
        active
          ? 'bg-[var(--accent-soft)]'
          : 'hover:bg-[var(--bg-surface-2)]/80 active:scale-[0.99]'
      }`}
    >
      {showIndex && typeof index === 'number' && (
        <div className="w-6 text-center text-xs font-semibold tabular-nums text-[var(--text-muted)] shrink-0">
          {active && isPlaying ? (
            <span className="inline-flex items-end gap-[2px] h-3.5 justify-center">
              <span className="w-[2.5px] h-full bg-[var(--accent)] rounded-full playing-bar" />
              <span
                className="w-[2.5px] h-full bg-[var(--accent)] rounded-full playing-bar"
                style={{ animationDelay: '0.18s' }}
              />
              <span
                className="w-[2.5px] h-full bg-[var(--accent)] rounded-full playing-bar"
                style={{ animationDelay: '0.35s' }}
              />
            </span>
          ) : (
            <span className={active ? 'text-[var(--accent)]' : ''}>{index + 1}</span>
          )}
        </div>
      )}

      <div className="relative shrink-0">
        <ArtworkImage
          src={track.thumbnailUrl}
          alt={track.title}
          sizeHint={160}
          rounded="xs"
          className={compact ? 'w-11 h-11' : 'w-12 h-12'}
        />
        <div
          className={`absolute inset-0 rounded-[8px] flex items-center justify-center bg-black/45 transition-opacity ${
            active ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'
          }`}
        >
          {active && isPlaying ? (
            <span className="inline-flex items-end gap-[2px] h-4">
              <span className="w-[3px] h-full bg-white rounded-full playing-bar" />
              <span
                className="w-[3px] h-full bg-white rounded-full playing-bar"
                style={{ animationDelay: '0.2s' }}
              />
              <span
                className="w-[3px] h-full bg-white rounded-full playing-bar"
                style={{ animationDelay: '0.4s' }}
              />
            </span>
          ) : (
            <Play className="w-4 h-4 text-white fill-white ml-0.5" />
          )}
        </div>
      </div>

      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span
            className={`truncate font-semibold text-[15px] leading-snug ${
              active ? 'text-[var(--accent)]' : 'text-[var(--text-primary)]'
            }`}
          >
            {track.title}
          </span>
          {track.isExplicit && (
            <span className="shrink-0 text-[10px] font-bold px-1.5 py-0.2 rounded bg-[var(--bg-surface-3)] text-[var(--text-secondary)]">
              E
            </span>
          )}
          {track.format && (
            <span className="shrink-0 text-[10px] font-bold px-1.5 py-0.5 rounded-md bg-[var(--accent-soft)] text-[var(--accent)]">
              {track.format}
            </span>
          )}
        </div>
        <div className="flex items-center gap-1.5 text-[13px] text-[var(--text-secondary)] truncate">
          <span className="truncate">{track.artist}</span>
          {track.album && !compact && (
            <>
              <span className="opacity-40">•</span>
              <span className="truncate opacity-80">{track.album}</span>
            </>
          )}
          {extraMeta && (
            <>
              <span className="opacity-40">•</span>
              <span className="shrink-0 opacity-75">{extraMeta}</span>
            </>
          )}
        </div>
      </div>

      <div
        className="flex items-center gap-1 shrink-0"
        onClick={(e) => e.stopPropagation()}
      >
        <button
          type="button"
          onClick={() => void toggleLike(track)}
          aria-label={liked ? 'Unlike' : 'Like'}
          className={`p-2 rounded-full press-glyph transition-colors ${
            liked
              ? 'text-[var(--accent)]'
              : 'text-[var(--text-muted)] opacity-60 sm:opacity-0 sm:group-hover:opacity-100 hover:text-[var(--text-primary)]'
          }`}
        >
          <Heart className={`w-4 h-4 ${liked ? 'fill-current' : ''}`} />
        </button>

        {durationLabel && (
          <span className="hidden sm:inline-block w-11 text-right text-xs font-medium tabular-nums text-[var(--text-muted)]">
            {durationLabel}
          </span>
        )}

        <div className="relative" ref={menuRef}>
          <button
            type="button"
            onClick={() => setMenuOpen((v) => !v)}
            aria-label="Track options"
            className="p-2 rounded-full text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-surface-3)]/70 transition-colors"
          >
            <MoreHorizontal className="w-4 h-4" />
          </button>

          {menuOpen && (
            <div className="absolute right-0 top-full mt-1.5 z-40 w-52 rounded-[16px] glass-elevated p-1.5 shadow-2xl">
              <button
                type="button"
                onClick={() => {
                  playNextInQueue(track);
                  setMenuOpen(false);
                }}
                className="w-full flex items-center gap-2.5 px-3 py-2 text-sm font-medium rounded-[10px] hover:bg-[var(--glass-pill-active)] text-left"
              >
                <ListPlus className="w-4 h-4 text-[var(--accent)]" />
                <span>{t('player.playNext')}</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  addToQueue(track);
                  setMenuOpen(false);
                }}
                className="w-full flex items-center gap-2.5 px-3 py-2 text-sm font-medium rounded-[10px] hover:bg-[var(--glass-pill-active)] text-left"
              >
                <ListEnd className="w-4 h-4 text-[var(--text-secondary)]" />
                <span>{t('player.addToQueue')}</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  openPlaylistPicker(track);
                  setMenuOpen(false);
                }}
                className="w-full flex items-center gap-2.5 px-3 py-2 text-sm font-medium rounded-[10px] hover:bg-[var(--glass-pill-active)] text-left"
              >
                <FolderPlus className="w-4 h-4 text-[var(--text-secondary)]" />
                <span>{t('player.addToPlaylist')}</span>
              </button>
              {track.source === 'youtube' && (
                <button
                  type="button"
                  onClick={() => {
                    void startRadio(track);
                    setMenuOpen(false);
                  }}
                  className="w-full flex items-center gap-2.5 px-3 py-2 text-sm font-medium rounded-[10px] hover:bg-[var(--glass-pill-active)] text-left"
                >
                  <Radio className="w-4 h-4 text-[var(--text-secondary)]" />
                  <span>{t('player.startRadio')}</span>
                </button>
              )}
              {onRemove && (
                <>
                  <div className="my-1 border-t border-[var(--border-subtle)]" />
                  <button
                    type="button"
                    onClick={() => {
                      onRemove();
                      setMenuOpen(false);
                    }}
                    className="w-full flex items-center gap-2.5 px-3 py-2 text-sm font-medium rounded-[10px] text-[var(--error)] hover:bg-[var(--error)]/10 text-left"
                  >
                    <Trash2 className="w-4 h-4" />
                    <span>{removeLabel || t('common.delete')}</span>
                  </button>
                </>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
