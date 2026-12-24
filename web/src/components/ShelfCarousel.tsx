import React from 'react';
import { useNavigate } from 'react-router-dom';
import { ChevronRight, Play } from 'lucide-react';
import type { Shelf, ShelfItem, Track } from '../types/api';
import { shelfItemToTrack } from '../api/client';
import { ArtworkImage } from './ArtworkImage';
import { TrackRow } from './TrackRow';
import { usePlayer } from '../store/PlayerContext';

interface ShelfCarouselProps {
  shelf: Shelf;
}

export const ShelfCarousel: React.FC<ShelfCarouselProps> = ({ shelf }) => {
  const navigate = useNavigate();
  const { playTrack } = usePlayer();

  if (!shelf.items || shelf.items.length === 0) return null;

  const playableTracks = shelf.items
    .map(shelfItemToTrack)
    .filter((t): t is Track => t !== null);

  const handleItemClick = (item: ShelfItem) => {
    if (item.browseType === 'track' || (item.videoId && item.browseType === 'other')) {
      const tr = shelfItemToTrack(item);
      if (tr) {
        const idx = playableTracks.findIndex((t) => t.videoId === tr.videoId);
        void playTrack(tr, playableTracks.length > 1 ? playableTracks : undefined, idx >= 0 ? idx : 0);
        return;
      }
    }
    if (item.browseId) {
      navigate(`/browse/${encodeURIComponent(item.browseId)}`);
      return;
    }
    const fallback = shelfItemToTrack(item);
    if (fallback) void playTrack(fallback);
  };

  return (
    <section className="space-y-3.5">
      <div className="flex items-end justify-between gap-4">
        <div className="min-w-0">
          {shelf.subtitle && (
            <p className="text-[11px] font-bold uppercase tracking-[0.08em] text-[var(--text-muted)] mb-0.5">
              {shelf.subtitle}
            </p>
          )}
          <h2 className="text-[22px] font-bold tracking-[-0.015em] text-[var(--text-primary)] truncate">
            {shelf.title}
          </h2>
        </div>

        {shelf.moreBrowseId && (
          <button
            type="button"
            onClick={() =>
              navigate(
                `/browse/${encodeURIComponent(shelf.moreBrowseId!)}${
                  shelf.moreParams ? `?params=${encodeURIComponent(shelf.moreParams)}` : ''
                }`
              )
            }
            className="shrink-0 inline-flex items-center gap-1 text-xs font-semibold text-[var(--accent)] hover:opacity-80 px-2.5 py-1.5 rounded-full bg-[var(--accent-soft)]"
          >
            <span>More</span>
            <ChevronRight className="w-3.5 h-3.5" />
          </button>
        )}
      </div>

      {/* Speed Dial 3x3 compact visual grid */}
      {shelf.layout === 'speedDial' && (
        <div className="grid grid-cols-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-2.5">
          {shelf.items.slice(0, 9).map((item, i) => (
            <button
              key={`${item.videoId || item.browseId || i}-${i}`}
              type="button"
              onClick={() => handleItemClick(item)}
              className="group relative aspect-square rounded-[16px] overflow-hidden press-card text-left"
            >
              <ArtworkImage
                src={item.thumbnailUrl}
                alt={item.title}
                sizeHint={480}
                rounded="md"
                className="w-full h-full"
              />
              <div className="absolute inset-0 bg-gradient-to-t from-black/85 via-black/20 to-transparent" />
              <div className="absolute bottom-2 left-2.5 right-2.5">
                <p className="text-xs sm:text-[13px] font-bold text-white leading-tight line-clamp-2 drop-shadow">
                  {item.title}
                </p>
              </div>
              <div className="absolute top-2 right-2 w-8 h-8 rounded-full glass-elevated flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                <Play className="w-3.5 h-3.5 text-white fill-white ml-0.5" />
              </div>
            </button>
          ))}
        </div>
      )}

      {/* 4-Row Horizontal Columns (Quick Picks / Listen Again style) */}
      {shelf.layout === 'list' && (
        <div className="flex gap-3 overflow-x-auto pb-2 no-scrollbar snap-x snap-mandatory">
          {Array.from({ length: Math.ceil(shelf.items.length / 4) }).map((_, colIdx) => {
            const slice = shelf.items.slice(colIdx * 4, colIdx * 4 + 4);
            return (
              <div
                key={colIdx}
                className="w-[310px] sm:w-[360px] shrink-0 snap-start space-y-1 bg-[var(--bg-surface)]/70 rounded-[18px] p-1.5 border border-[var(--border-subtle)]"
              >
                {slice.map((item, rowIdx) => {
                  const tr = shelfItemToTrack(item);
                  if (tr) {
                    const qIdx = playableTracks.findIndex((p) => p.videoId === tr.videoId);
                    return (
                      <TrackRow
                        key={`${tr.videoId}-${rowIdx}`}
                        track={tr}
                        compact
                        onPlay={() =>
                          void playTrack(
                            tr,
                            playableTracks.length > 1 ? playableTracks : undefined,
                            qIdx >= 0 ? qIdx : 0
                          )
                        }
                      />
                    );
                  }
                  return (
                    <button
                      key={`${item.browseId || rowIdx}-${rowIdx}`}
                      type="button"
                      onClick={() => handleItemClick(item)}
                      className="w-full flex items-center gap-3 p-2 rounded-[12px] hover:bg-[var(--bg-surface-2)] text-left"
                    >
                      <ArtworkImage
                        src={item.thumbnailUrl}
                        alt={item.title}
                        sizeHint={160}
                        rounded={item.browseType === 'artist' ? 'full' : 'xs'}
                        className="w-11 h-11"
                      />
                      <div className="min-w-0 flex-1">
                        <p className="font-semibold text-sm truncate text-[var(--text-primary)]">
                          {item.title}
                        </p>
                        <p className="text-xs truncate text-[var(--text-secondary)]">
                          {item.subtitle}
                        </p>
                      </div>
                    </button>
                  );
                })}
              </div>
            );
          })}
        </div>
      )}

      {/* Video Widescreen Cards */}
      {shelf.layout === 'video' && (
        <div className="flex gap-4 overflow-x-auto pb-2 no-scrollbar snap-x">
          {shelf.items.map((item, i) => (
            <button
              key={`${item.videoId || item.browseId || i}-${i}`}
              type="button"
              onClick={() => handleItemClick(item)}
              className="group w-[250px] sm:w-[290px] shrink-0 snap-start text-left press-card"
            >
              <div className="relative aspect-video rounded-[16px] overflow-hidden mb-2.5">
                <ArtworkImage
                  src={item.thumbnailUrl}
                  alt={item.title}
                  sizeHint={480}
                  rounded="md"
                  className="w-full h-full"
                />
                <div className="absolute inset-0 bg-black/25 opacity-0 group-hover:opacity-100 transition-opacity flex items-center justify-center">
                  <span className="w-12 h-12 rounded-full glass-elevated flex items-center justify-center">
                    <Play className="w-5 h-5 text-white fill-white ml-0.5" />
                  </span>
                </div>
                {item.durationText && (
                  <span className="absolute bottom-2 right-2 text-[11px] font-semibold px-2 py-0.5 rounded-full bg-black/75 text-white backdrop-blur-md">
                    {item.durationText}
                  </span>
                )}
              </div>
              <p className="font-semibold text-[15px] text-[var(--text-primary)] truncate">
                {item.title}
              </p>
              <p className="text-[13px] text-[var(--text-secondary)] truncate">{item.subtitle}</p>
            </button>
          ))}
        </div>
      )}

      {/* Standard Editorial / Album / Artist / Playlist Squircle Carousel */}
      {shelf.layout === 'cards' && (
        <div className="flex gap-4 overflow-x-auto pb-2 no-scrollbar snap-x">
          {shelf.items.map((item, i) => {
            const isArtist = item.browseType === 'artist';
            return (
              <button
                key={`${item.videoId || item.browseId || i}-${i}`}
                type="button"
                onClick={() => handleItemClick(item)}
                className="group w-[156px] sm:w-[178px] shrink-0 snap-start text-left press-card"
              >
                <div className="relative aspect-square mb-2.5">
                  <ArtworkImage
                    src={item.thumbnailUrl}
                    alt={item.title}
                    sizeHint={480}
                    rounded={isArtist ? 'full' : 'md'}
                    className="w-full h-full shadow-lg"
                  />
                  <div
                    className={`absolute bottom-2.5 right-2.5 w-10 h-10 rounded-full bg-[var(--accent)] text-[var(--on-accent)] shadow-xl flex items-center justify-center opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 transition-all duration-200 ${
                      isArtist ? 'right-1/2 translate-x-1/2 bottom-3' : ''
                    }`}
                  >
                    <Play className="w-4 h-4 fill-current ml-0.5" />
                  </div>
                </div>
                <p
                  className={`font-semibold text-[15px] leading-snug text-[var(--text-primary)] line-clamp-1 ${
                    isArtist ? 'text-center' : ''
                  }`}
                >
                  {item.title}
                </p>
                <p
                  className={`text-[13px] text-[var(--text-secondary)] line-clamp-2 mt-0.5 ${
                    isArtist ? 'text-center' : ''
                  }`}
                >
                  {item.subtitle}
                </p>
              </button>
            );
          })}
        </div>
      )}
    </section>
  );
};
