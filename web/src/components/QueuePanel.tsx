import React from 'react';
import { ArrowUp, ArrowDown, Trash2, Waves, ListMusic, Play } from 'lucide-react';
import { usePlayer } from '../store/PlayerContext';
import { useSettings } from '../store/SettingsContext';
import { ArtworkImage } from './ArtworkImage';
import { formatDuration } from '../lib/format';

export const QueuePanel: React.FC = () => {
  const {
    queue,
    queueIndex,
    isPlaying,
    playQueueAt,
    removeFromQueue,
    moveQueueItem,
    clearQueue,
  } = usePlayer();
  const { settings, t } = useSettings();

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="shrink-0 flex items-center justify-between gap-2 pb-3 border-b border-white/10">
        <div className="flex items-center gap-2">
          <h3 className="font-bold text-base">{t('player.queue')}</h3>
          <span className="text-xs px-2 py-0.5 rounded-full bg-white/12 font-semibold tabular-nums">
            {queue.length}
          </span>
          {settings.crossfadeSeconds > 0 && (
            <span className="inline-flex items-center gap-1 text-[11px] font-semibold px-2.5 py-0.5 rounded-full bg-[var(--accent-soft)] text-[var(--accent)]">
              <Waves className="w-3 h-3" />
              {t('player.automixActive')} · {settings.crossfadeSeconds}s
            </span>
          )}
        </div>

        {queue.length > 1 && (
          <button
            type="button"
            onClick={clearQueue}
            className="text-xs font-semibold px-3 py-1.5 rounded-full bg-white/10 hover:bg-white/20 transition-colors"
          >
            {t('player.clearQueue')}
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto py-3 space-y-1 no-scrollbar">
        {queue.length === 0 ? (
          <div className="h-full min-h-[220px] flex flex-col items-center justify-center text-center opacity-65 px-4">
            <ListMusic className="w-10 h-10 mb-2.5" />
            <p className="text-sm">{t('player.emptyQueue')}</p>
          </div>
        ) : (
          queue.map((track, idx) => {
            const active = idx === queueIndex;
            const past = idx < queueIndex;
            return (
              <div
                key={`${track.videoId}-${idx}`}
                onClick={() => void playQueueAt(idx)}
                className={`group flex items-center gap-3 p-2 rounded-[14px] cursor-pointer transition-colors ${
                  active
                    ? 'bg-white/16 shadow-inner'
                    : past
                      ? 'opacity-45 hover:opacity-85 hover:bg-white/8'
                      : 'hover:bg-white/10'
                }`}
              >
                <div className="relative shrink-0">
                  <ArtworkImage
                    src={track.thumbnailUrl}
                    alt={track.title}
                    sizeHint={160}
                    rounded="xs"
                    className="w-10 h-10"
                  />
                  {active && isPlaying ? (
                    <div className="absolute inset-0 rounded-[8px] bg-black/45 flex items-center justify-center">
                      <span className="inline-flex items-end gap-[2px] h-3.5">
                        <span className="w-[2.5px] h-full bg-white rounded-full playing-bar" />
                        <span
                          className="w-[2.5px] h-full bg-white rounded-full playing-bar"
                          style={{ animationDelay: '0.2s' }}
                        />
                        <span
                          className="w-[2.5px] h-full bg-white rounded-full playing-bar"
                          style={{ animationDelay: '0.35s' }}
                        />
                      </span>
                    </div>
                  ) : (
                    <div className="absolute inset-0 rounded-[8px] bg-black/40 opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity">
                      <Play className="w-3.5 h-3.5 text-white fill-white ml-0.5" />
                    </div>
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  <p className="text-sm font-semibold truncate">
                    {track.title}
                  </p>
                  <p className="text-xs opacity-70 truncate">
                    {track.artist}
                    {track.durationMs > 0 ? ` · ${formatDuration(track.durationMs)}` : ''}
                  </p>
                </div>

                <div
                  className="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity"
                  onClick={(e) => e.stopPropagation()}
                >
                  <button
                    type="button"
                    disabled={idx === 0}
                    onClick={() => moveQueueItem(idx, idx - 1)}
                    className="p-1.5 rounded-full hover:bg-white/15 disabled:opacity-25"
                    aria-label="Move up"
                  >
                    <ArrowUp className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    disabled={idx === queue.length - 1}
                    onClick={() => moveQueueItem(idx, idx + 1)}
                    className="p-1.5 rounded-full hover:bg-white/15 disabled:opacity-25"
                    aria-label="Move down"
                  >
                    <ArrowDown className="w-3.5 h-3.5" />
                  </button>
                  {!active && (
                    <button
                      type="button"
                      onClick={() => removeFromQueue(idx)}
                      className="p-1.5 rounded-full hover:bg-white/15 text-[#FF453A]"
                      aria-label="Remove"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
};
