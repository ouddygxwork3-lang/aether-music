import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Search as SearchIcon,
  X,
  Play,
  Sparkles,
  Clock,
  Globe,
  HardDrive,
  Loader2,
  ChevronDown,
} from 'lucide-react';
import { api, shelfItemToTrack } from '../api/client';
import type { MoodSection, SearchFilter, SearchResponse, ShelfItem } from '../types/api';
import { useSettings } from '../store/SettingsContext';
import { usePlayer } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { TrackRow } from '../components/TrackRow';
import { ArtworkImage } from '../components/ArtworkImage';
import { cachedRecentSearches, loadRecentSearches, saveRecentSearches } from '../lib/recentSearches';

/** `more` without what `shown` already has. */
function addNew<T>(shown: T[], more: T[], id: (item: T) => string | null): T[] {
  const seen = new Set(shown.map(id));
  return [...shown, ...more.filter((item) => !seen.has(id(item)))];
}

const FILTER_OPTIONS: Array<{ key: SearchFilter; labelKey: 'search.filter.all' | 'search.filter.songs' | 'search.filter.videos' | 'search.filter.albums' | 'search.filter.artists' | 'search.filter.playlists' }> = [
  { key: 'all', labelKey: 'search.filter.all' },
  { key: 'songs', labelKey: 'search.filter.songs' },
  { key: 'videos', labelKey: 'search.filter.videos' },
  { key: 'albums', labelKey: 'search.filter.albums' },
  { key: 'artists', labelKey: 'search.filter.artists' },
  { key: 'playlists', labelKey: 'search.filter.playlists' },
];

export const SearchPage: React.FC = () => {
  const { t } = useSettings();
  const { playTrack } = usePlayer();
  const { localTracks } = useLibrary();
  const navigate = useNavigate();

  const [query, setQuery] = useState('');
  const [source, setSource] = useState<'online' | 'local'>('online');
  const [filter, setFilter] = useState<SearchFilter>('all');
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [showSuggestions, setShowSuggestions] = useState(false);
  const [results, setResults] = useState<SearchResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [moodSections, setMoodSections] = useState<MoodSection[]>([]);
  const [loadingMore, setLoadingMore] = useState(false);
  const [recentSearches, setRecentSearches] = useState<string[]>(cachedRecentSearches);

  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    void loadRecentSearches().then((saved) =>
      setRecentSearches((shown) => (shown.length > 0 ? shown : saved))
    );
  }, []);

  useEffect(() => {
    void api
      .getMoods()
      .then((res) => setMoodSections(res.sections ?? []))
      .catch(() => undefined);
  }, []);

  // Debounced search suggestions (250ms per §8.4)
  useEffect(() => {
    if (source !== 'online' || query.trim().length < 1) {
      setSuggestions([]);
      return;
    }
    const timer = window.setTimeout(() => {
      void api
        .searchSuggestions(query.trim())
        .then((res) => setSuggestions(res.suggestions ?? []))
        .catch(() => setSuggestions([]));
    }, 250);
    return () => window.clearTimeout(timer);
  }, [query, source]);

  const executeSearch = async (q: string, activeFilter: SearchFilter = filter) => {
    const trimmed = q.trim();
    if (!trimmed) {
      setResults(null);
      return;
    }
    setShowSuggestions(false);
    const recent = [trimmed, ...recentSearches.filter((item) => item !== trimmed)].slice(0, 8);
    setRecentSearches(recent);
    saveRecentSearches(recent);

    if (source === 'local') return;

    setLoading(true);
    try {
      const res = await api.search(trimmed, activeFilter);
      setResults(res);
    } catch {
      setResults(null);
    } finally {
      setLoading(false);
    }
  };

  const loadMore = async () => {
    if (!results?.continuation || loadingMore) return;
    setLoadingMore(true);
    try {
      const more = await api.search(results.query, filter, results.continuation);
      setResults((shown) =>
        shown === results
          ? {
              ...shown,
              tracks: addNew(shown.tracks, more.tracks, (track) => track.videoId),
              albums: addNew(shown.albums, more.albums, (item) => item.browseId),
              artists: addNew(shown.artists, more.artists, (item) => item.browseId),
              playlists: addNew(shown.playlists, more.playlists, (item) => item.browseId),
              continuation: more.continuation,
            }
          : shown // another search replaced it meanwhile
      );
    } catch {
      // the button stays, to try again
    } finally {
      setLoadingMore(false);
    }
  };

  // Re-query when filter changes and a query is active
  useEffect(() => {
    if (source === 'online' && results && query.trim()) {
      void executeSearch(query, filter);
    }
  }, [filter]);

  const filteredLocalTracks = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return localTracks.map((r) => r.track);
    return localTracks
      .map((r) => r.track)
      .filter(
        (tr) =>
          tr.title.toLowerCase().includes(q) ||
          tr.artist.toLowerCase().includes(q) ||
          (tr.album || '').toLowerCase().includes(q)
      );
  }, [localTracks, query]);

  const openBrowseItem = (item: ShelfItem) => {
    if (item.browseType === 'track' && item.videoId) {
      const tr = shelfItemToTrack(item);
      if (tr) void playTrack(tr);
      return;
    }
    if (item.browseId) {
      navigate(`/browse/${encodeURIComponent(item.browseId)}`);
      return;
    }
    const tr = shelfItemToTrack(item);
    if (tr) void playTrack(tr);
  };

  const renderShelfRow = (title: string, items: ShelfItem[], circular = false) => {
    if (!items.length) return null;
    return (
      <section className="space-y-3">
        <h2 className="text-lg font-bold">{title}</h2>
        <div className="flex gap-4 overflow-x-auto pb-2 no-scrollbar">
          {items.map((item, idx) => (
            <button
              key={`${item.browseId || item.videoId || idx}-${idx}`}
              type="button"
              onClick={() => openBrowseItem(item)}
              className="w-[152px] shrink-0 text-left press-card group"
            >
              <ArtworkImage
                src={item.thumbnailUrl}
                alt={item.title}
                sizeHint={480}
                rounded={circular ? 'full' : 'md'}
                className="w-[152px] h-[152px] mb-2 shadow-md"
              />
              <p className={`text-sm font-semibold truncate ${circular ? 'text-center' : ''}`}>
                {item.title}
              </p>
              <p
                className={`text-xs text-[var(--text-secondary)] truncate ${
                  circular ? 'text-center' : ''
                }`}
              >
                {item.subtitle}
              </p>
            </button>
          ))}
        </div>
      </section>
    );
  };

  return (
    <div className="space-y-6 pb-6">
      {/* Search Bar + Source Toggle */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h1 className="text-3xl font-extrabold tracking-[-0.025em]">{t('nav.search')}</h1>

          <div className="inline-flex p-1 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)]">
            <button
              type="button"
              onClick={() => setSource('online')}
              className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-xs font-bold transition-all ${
                source === 'online'
                  ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                  : 'text-[var(--text-secondary)]'
              }`}
            >
              <Globe className="w-3.5 h-3.5" />
              <span>{t('search.source.online')}</span>
            </button>
            <button
              type="button"
              onClick={() => setSource('local')}
              className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-xs font-bold transition-all ${
                source === 'local'
                  ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                  : 'text-[var(--text-secondary)]'
              }`}
            >
              <HardDrive className="w-3.5 h-3.5" />
              <span>{t('search.source.local')}</span>
            </button>
          </div>
        </div>

        {/* Floating Liquid Glass Input + Suggestions Dropdown */}
        <div className="relative">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void executeSearch(query);
            }}
            className="relative flex items-center"
          >
            <SearchIcon className="absolute left-4 w-5 h-5 text-[var(--text-muted)] pointer-events-none" />
            <input
              ref={inputRef}
              type="text"
              value={query}
              onFocus={() => setShowSuggestions(true)}
              onChange={(e) => {
                setQuery(e.target.value);
                setShowSuggestions(true);
              }}
              placeholder={t('search.placeholder')}
              className="w-full pl-12 pr-12 py-3.5 rounded-full glass-surface text-sm sm:text-base font-medium outline-none focus:ring-2 focus:ring-[var(--accent)]"
            />
            {query && (
              <button
                type="button"
                onClick={() => {
                  setQuery('');
                  setResults(null);
                  setSuggestions([]);
                  inputRef.current?.focus();
                }}
                className="absolute right-3.5 p-1.5 rounded-full hover:bg-[var(--glass-pill-active)]"
                aria-label="Clear search"
              >
                <X className="w-4 h-4" />
              </button>
            )}
          </form>

          {/* Instant Suggestions Dropdown */}
          {source === 'online' && showSuggestions && suggestions.length > 0 && (
            <div className="absolute left-0 right-0 top-full mt-2 z-30 rounded-[20px] glass-elevated p-2 space-y-0.5 shadow-2xl">
              {suggestions.slice(0, 7).map((s) => (
                <button
                  key={s}
                  type="button"
                  onClick={() => {
                    setQuery(s);
                    void executeSearch(s);
                  }}
                  className="w-full flex items-center gap-3 px-3.5 py-2.5 rounded-[12px] hover:bg-[var(--glass-pill-active)] text-sm font-medium text-left"
                >
                  <SearchIcon className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
                  <span className="truncate">{s}</span>
                </button>
              ))}
            </div>
          )}
        </div>

        {/* Category Filter Pills (Online Mode) */}
        {source === 'online' && (
          <div className="flex items-center gap-2 overflow-x-auto no-scrollbar pb-1">
            {FILTER_OPTIONS.map((f) => {
              const active = filter === f.key;
              return (
                <button
                  key={f.key}
                  type="button"
                  onClick={() => setFilter(f.key)}
                  className={`px-4 py-1.5 rounded-full text-xs font-bold shrink-0 transition-all press-card ${
                    active
                      ? 'bg-[var(--text-primary)] text-[var(--bg-canvas)] shadow'
                      : 'bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {t(f.labelKey)}
                </button>
              );
            })}
          </div>
        )}
      </div>

      {/* LOCAL SEARCH MODE */}
      {source === 'local' ? (
        <div className="space-y-3">
          <h2 className="text-lg font-bold">
            {t('nav.local')} ({filteredLocalTracks.length})
          </h2>
          {filteredLocalTracks.length === 0 ? (
            <p className="text-sm text-[var(--text-secondary)] py-8 text-center">
              {t('search.noResults')}
            </p>
          ) : (
            <div className="space-y-1">
              {filteredLocalTracks.map((tr, i) => (
                <TrackRow
                  key={tr.videoId}
                  track={tr}
                  onPlay={() => void playTrack(tr, filteredLocalTracks, i)}
                />
              ))}
            </div>
          )}
        </div>
      ) : loading ? (
        <div className="py-16 flex flex-col items-center justify-center gap-3 text-[var(--text-secondary)]">
          <Loader2 className="w-7 h-7 animate-spin text-[var(--accent)]" />
          <p className="text-sm font-medium">{t('common.loading')}</p>
        </div>
      ) : results ? (
        /* ONLINE SEARCH RESULTS */
        <div className="space-y-8">
          {/* Top Result Card */}
          {results.topResult && (
            <section className="space-y-3">
              <h2 className="text-lg font-bold">{t('search.topResult')}</h2>
              <button
                type="button"
                onClick={() => openBrowseItem(results.topResult!)}
                className="w-full max-w-xl flex items-center gap-4 p-4 rounded-[22px] glass-surface hover:brightness-110 text-left press-card"
              >
                <ArtworkImage
                  src={results.topResult.thumbnailUrl}
                  alt={results.topResult.title}
                  sizeHint={480}
                  rounded={results.topResult.browseType === 'artist' ? 'full' : 'md'}
                  className="w-20 h-20 shadow-lg"
                />
                <div className="min-w-0 flex-1">
                  <span className="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded-full bg-[var(--accent-soft)] text-[var(--accent)]">
                    {results.topResult.browseType}
                  </span>
                  <p className="text-xl font-extrabold truncate mt-1">{results.topResult.title}</p>
                  <p className="text-sm text-[var(--text-secondary)] truncate">
                    {results.topResult.subtitle}
                  </p>
                </div>
                <span className="w-12 h-12 rounded-full bg-[var(--accent)] text-[var(--on-accent)] flex items-center justify-center shadow-lg shrink-0">
                  <Play className="w-5 h-5 fill-current ml-0.5" />
                </span>
              </button>
            </section>
          )}

          {/* Songs */}
          {results.tracks.length > 0 && (
            <section className="space-y-2.5">
              <h2 className="text-lg font-bold">{t('search.filter.songs')}</h2>
              <div className="rounded-[20px] bg-[var(--bg-surface)]/80 border border-[var(--border-subtle)] p-2 space-y-0.5">
                {results.tracks.map((tr, idx) => (
                  <TrackRow
                    key={`${tr.videoId}-${idx}`}
                    track={tr}
                    onPlay={() => void playTrack(tr, results.tracks, idx)}
                  />
                ))}
              </div>
            </section>
          )}

          {renderShelfRow(t('search.filter.albums'), results.albums)}
          {renderShelfRow(t('search.filter.artists'), results.artists, true)}
          {renderShelfRow(t('search.filter.playlists'), results.playlists)}

          {results.continuation && (
            <div className="flex justify-center">
              <button
                type="button"
                disabled={loadingMore}
                onClick={() => void loadMore()}
                className="inline-flex items-center gap-2 px-6 py-2.5 rounded-full glass-surface text-sm font-bold"
              >
                <ChevronDown className="w-4 h-4" />
                <span>{loadingMore ? t('common.loading') : t('home.loadMore')}</span>
              </button>
            </div>
          )}

          {!results.topResult &&
            results.tracks.length === 0 &&
            results.albums.length === 0 &&
            results.artists.length === 0 &&
            results.playlists.length === 0 && (
              <p className="text-center text-sm text-[var(--text-secondary)] py-12">
                {t('search.noResults')}
              </p>
            )}
        </div>
      ) : (
        /* EMPTY QUERY: Recent Searches + Moods & Genres Grid */
        <div className="space-y-8">
          {recentSearches.length > 0 && (
            <section className="space-y-3">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-bold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
                  <Clock className="w-3.5 h-3.5" />
                  {t('search.recent')}
                </h2>
                <button
                  type="button"
                  onClick={() => {
                    setRecentSearches([]);
                    saveRecentSearches([]);
                  }}
                  className="text-xs font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                >
                  {t('library.clearHistory')}
                </button>
              </div>
              <div className="flex flex-wrap gap-2">
                {recentSearches.map((rs) => (
                  <button
                    key={rs}
                    type="button"
                    onClick={() => {
                      setQuery(rs);
                      void executeSearch(rs);
                    }}
                    className="px-4 py-2 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] hover:bg-[var(--bg-surface-2)] text-sm font-medium"
                  >
                    {rs}
                  </button>
                ))}
              </div>
            </section>
          )}

          {moodSections.length > 0 && (
            <div className="space-y-7">
              <h2 className="text-xl font-bold flex items-center gap-2">
                <Sparkles className="w-5 h-5 text-[var(--accent)]" />
                {t('search.browseMoods')}
              </h2>
              {moodSections.map((sec, sIdx) => (
                <section key={`${sec.title}-${sIdx}`} className="space-y-3">
                  <h3 className="text-sm font-bold uppercase tracking-wider text-[var(--text-muted)]">
                    {sec.title}
                  </h3>
                  <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-2.5">
                    {sec.items.map((mood, mIdx) => (
                      <button
                        key={`${mood.browseId}-${mIdx}`}
                        type="button"
                        onClick={() =>
                          navigate(
                            `/browse/${encodeURIComponent(mood.browseId)}${
                              mood.params ? `?params=${encodeURIComponent(mood.params)}` : ''
                            }`
                          )
                        }
                        className="relative overflow-hidden h-16 rounded-[14px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] hover:bg-[var(--bg-surface-2)] px-4 flex items-center text-left press-card"
                      >
                        <span
                          className="absolute left-0 top-0 bottom-0 w-1.5"
                          style={{ backgroundColor: mood.colorHex || 'var(--accent)' }}
                        />
                        <span className="text-sm font-bold line-clamp-2 pl-1.5">{mood.title}</span>
                      </button>
                    ))}
                  </div>
                </section>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
