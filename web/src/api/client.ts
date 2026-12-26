import { getApiBaseUrl } from '../bridge/android';
import type {
  ApiErrorEnvelope,
  ApkInfoResponse,
  AppSettings,
  AudioQuality,
  BrowseResponse,
  ChartsResponse,
  ExploreResponse,
  HealthResponse,
  HistoryEntry,
  HomeResponse,
  LanguageCode,
  LikesResponse,
  LocalTrackRecord,
  LyricsResponse,
  LyricsTranslateResponse,
  MoodsResponse,
  PlaylistDetail,
  PlaylistSummary,
  ReplayResponse,
  SearchFilter,
  SearchResponse,
  SearchSuggestionsResponse,
  ShelfItem,
  Track,
  TrackResolveResponse,
} from '../types/api';

export class ApiError extends Error {
  status: number;
  code: string;
  retryable: boolean;

  constructor(status: number, code: string, message: string, retryable = false) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.retryable = retryable;
  }
}

/** `/download` stays open so a phone can scan the QR code and fetch the APK without the password. */
export function needsLogin(status: number, pathname: string): boolean {
  return status === 401 && pathname !== '/login' && pathname !== '/download';
}

function buildUrl(path: string, params?: Record<string, string | number | boolean | null | undefined>): string {
  const base = getApiBaseUrl();
  const query = new URLSearchParams();
  if (params) {
    for (const [k, v] of Object.entries(params)) {
      if (v !== undefined && v !== null && v !== '') {
        query.set(k, String(v));
      }
    }
  }
  const qs = query.toString();
  return `${base}${path}${qs ? `?${qs}` : ''}`;
}

async function send(path: string, init?: RequestInit, params?: Record<string, string | number | boolean | null | undefined>): Promise<Response> {
  const url = buildUrl(path, params);
  const res = await fetch(url, {
    ...init,
    headers: {
      Accept: 'application/json',
      ...(init?.body && !(init.body instanceof FormData) ? { 'Content-Type': 'application/json' } : {}),
      ...(init?.headers ?? {}),
    },
  });

  if (!res.ok) {
    let code = 'HTTP_ERROR';
    let message = `Request failed (${res.status})`;
    let retryable = res.status >= 500 || res.status === 429;
    try {
      const body = (await res.json()) as Partial<ApiErrorEnvelope>;
      if (body?.error) {
        code = body.error.code || code;
        message = body.error.message || message;
        retryable = Boolean(body.error.retryable);
      }
    } catch {
      // ignore non-json error body
    }
    if (needsLogin(res.status, window.location.pathname)) {
      window.location.assign('/login');
    }
    throw new ApiError(res.status, code, message, retryable);
  }

  return res;
}

async function request<T>(path: string, init?: RequestInit, params?: Record<string, string | number | boolean | null | undefined>): Promise<T> {
  return (await (await send(path, init, params)).json()) as T;
}

/**
 * Returns a CORS-safe artwork URL routed through /api/artwork for external HTTPS images,
 * or resolves local /api/local/:id/art URLs directly.
 */
export function artworkProxyUrl(rawUrl: string | null | undefined, size = 480): string | null {
  if (!rawUrl) return null;
  if (rawUrl.startsWith('/api/')) {
    return `${getApiBaseUrl()}${rawUrl}`;
  }
  if (rawUrl.startsWith('data:') || rawUrl.startsWith('blob:')) {
    return rawUrl;
  }
  if (rawUrl.startsWith('https://') || rawUrl.startsWith('http://')) {
    return buildUrl('/api/artwork', { url: rawUrl, size });
  }
  return rawUrl;
}

/**
 * Resolves the direct display URL for cards (prefers fast proxy so CORS/cookies/CSP never fail).
 */
export function displayArtworkUrl(rawUrl: string | null | undefined, size = 480): string | null {
  return artworkProxyUrl(rawUrl, size);
}

/**
 * Returns the playable audio stream URL for a Track (YouTube proxy or Local audio stream).
 */
export function trackStreamUrl(track: Track, quality: AudioQuality = 'auto', cacheBust?: number): string {
  if (track.source === 'local' || track.videoId.startsWith('local:')) {
    const id = track.localId || track.videoId.replace(/^local:/, '');
    return buildUrl(`/api/local/${encodeURIComponent(id)}/stream`, cacheBust ? { _r: cacheBust } : undefined);
  }
  return buildUrl(`/api/stream/${encodeURIComponent(track.videoId)}`, {
    quality,
    ...(cacheBust ? { _r: cacheBust } : {}),
  });
}

export function shelfItemToTrack(item: ShelfItem): Track | null {
  if (!item.videoId) return null;
  const artistName = item.subtitle.split('•')[0]?.trim() || item.subtitle || 'Unknown Artist';
  return {
    videoId: item.videoId,
    title: item.title,
    artist: artistName,
    artists: [{ name: artistName, browseId: item.artistId }],
    album: null,
    albumId: item.albumId,
    durationMs: item.durationMs || 0,
    durationText: item.durationText,
    thumbnailUrl: item.thumbnailUrl,
    isExplicit: item.isExplicit,
    isVideo: item.isVideo,
    source: item.videoId.startsWith('local:') ? 'local' : 'youtube',
    localId: item.videoId.startsWith('local:') ? item.videoId.slice(6) : null,
  };
}

export const api = {
  // Login (only on servers started with a password)
  login: (password: string) =>
    request<{ ok: true }>('/api/auth/login', {
      method: 'POST',
      body: JSON.stringify({ password }),
    }),

  // System & Health
  health: () => request<HealthResponse>('/api/health'),
  getSettings: () => request<AppSettings>('/api/settings'),
  updateSettings: (patch: Partial<AppSettings>) =>
    request<AppSettings>('/api/settings', {
      method: 'PUT',
      body: JSON.stringify(patch),
    }),
  getState: <T>(key: string) => request<{ value: T | null }>(`/api/state/${key}`),
  putState: (key: string, value: unknown) =>
    request<{ value: unknown }>(`/api/state/${key}`, {
      method: 'PUT',
      body: JSON.stringify({ value }),
    }),
  getApkInfo: () => request<ApkInfoResponse>('/api/apk/info'),
  getApkDownloadUrl: () => buildUrl('/api/apk/download'),

  // Discovery Feeds
  getHome: (params?: { continuation?: string | null; lang?: LanguageCode }) =>
    request<HomeResponse>('/api/home', undefined, {
      continuation: params?.continuation,
      lang: params?.lang,
    }),
  getExplore: (country = 'TH') =>
    request<ExploreResponse>('/api/explore', undefined, { country }),
  getCharts: (country = 'TH') =>
    request<ChartsResponse>('/api/charts', undefined, { country }),
  getMoods: () => request<MoodsResponse>('/api/moods'),
  search: (q: string, filter: SearchFilter = 'all', continuation?: string | null) =>
    request<SearchResponse>('/api/search', undefined, { q, filter, continuation }),
  searchSuggestions: (q: string) =>
    request<SearchSuggestionsResponse>('/api/search/suggestions', undefined, { q }),
  browse: (browseId: string, params?: string | null, continuation?: string | null) =>
    request<BrowseResponse>(`/api/browse/${encodeURIComponent(browseId)}`, undefined, {
      params,
      continuation,
    }),

  // Track & Lyrics
  resolveTrack: (videoId: string, includeRadio = true, quality?: AudioQuality) =>
    request<TrackResolveResponse>(`/api/track/${encodeURIComponent(videoId)}`, undefined, {
      includeRadio,
      quality,
    }),
  getLyrics: (params: {
    title: string;
    artist: string;
    album?: string | null;
    duration?: number;
    videoId?: string;
  }) =>
    request<LyricsResponse>('/api/lyrics', undefined, {
      title: params.title,
      artist: params.artist,
      album: params.album,
      duration: params.duration && params.duration > 0 ? Math.round(params.duration) : undefined,
      videoId: params.videoId,
    }),
  translateLyrics: (lines: string[], targetLang: string, sourceLang?: string) =>
    request<LyricsTranslateResponse>('/api/lyrics/translate', {
      method: 'POST',
      body: JSON.stringify({ lines, targetLang, ...(sourceLang ? { sourceLang } : {}) }),
    }),

  // Likes
  getLikes: () => request<LikesResponse>('/api/library/likes'),
  likeTrack: (track: Track) =>
    request<{ liked: true; videoId: string }>('/api/library/likes', {
      method: 'POST',
      body: JSON.stringify({ track }),
    }),
  unlikeTrack: (videoId: string) =>
    request<{ liked: false; videoId: string }>(
      `/api/library/likes/${encodeURIComponent(videoId)}`,
      { method: 'DELETE' }
    ),

  // Playlists
  getPlaylists: () => request<{ playlists: PlaylistSummary[] }>('/api/library/playlists'),
  createPlaylist: (name: string, description = '', tracks?: Track[]) =>
    request<{ playlist: PlaylistDetail }>('/api/library/playlists', {
      method: 'POST',
      body: JSON.stringify({ name, description, ...(tracks ? { tracks } : {}) }),
    }),
  getPlaylist: (id: string) =>
    request<{ playlist: PlaylistDetail }>(`/api/library/playlists/${encodeURIComponent(id)}`),
  updatePlaylist: (id: string, data: { name?: string; description?: string }) =>
    request<{ playlist: PlaylistDetail }>(`/api/library/playlists/${encodeURIComponent(id)}`, {
      method: 'PUT',
      body: JSON.stringify(data),
    }),
  deletePlaylist: (id: string) =>
    request<{ deleted: true; id: string }>(`/api/library/playlists/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),
  addTracksToPlaylist: (id: string, tracks: Track[]) =>
    request<{ playlist: PlaylistDetail }>(
      `/api/library/playlists/${encodeURIComponent(id)}/tracks`,
      {
        method: 'POST',
        body: JSON.stringify({ tracks }),
      }
    ),
  removeTrackFromPlaylist: (id: string, entryId: string) =>
    request<{ playlist: PlaylistDetail }>(
      `/api/library/playlists/${encodeURIComponent(id)}/tracks/${encodeURIComponent(entryId)}`,
      { method: 'DELETE' }
    ),
  reorderPlaylistTracks: (id: string, orderedEntryIds: string[]) =>
    request<{ playlist: PlaylistDetail }>(
      `/api/library/playlists/${encodeURIComponent(id)}/tracks/reorder`,
      {
        method: 'PUT',
        body: JSON.stringify({ orderedEntryIds }),
      }
    ),
  getPlaylistExportUrl: (id: string, format: 'json' | 'm3u8') =>
    buildUrl(`/api/library/playlists/${encodeURIComponent(id)}/export`, { format }),
  exportPlaylist: async (id: string, format: 'json' | 'm3u8'): Promise<Blob> =>
    (await send(`/api/library/playlists/${encodeURIComponent(id)}/export`, undefined, { format })).blob(),
  importPlaylist: (format: 'json' | 'm3u8', content: string, name?: string) =>
    request<{ playlist: PlaylistDetail; importedCount: number; skippedCount: number }>(
      '/api/library/playlists/import',
      {
        method: 'POST',
        body: JSON.stringify({ format, content, ...(name ? { name } : {}) }),
      }
    ),

  // History & Replay
  getHistory: (limit = 100) =>
    request<{ entries: HistoryEntry[] }>('/api/library/history', undefined, { limit }),
  recordHistory: (track: Track, playedMs: number) =>
    request<{ id: number; playedAt: string }>('/api/library/history', {
      method: 'POST',
      body: JSON.stringify({ track, playedMs: Math.round(playedMs) }),
    }),
  updateHistoryEntry: (id: number, playedMs: number) =>
    request<{ updated: true }>(`/api/library/history/${id}`, {
      method: 'PATCH',
      body: JSON.stringify({ playedMs }),
    }),
  deleteHistoryEntry: (id: number) =>
    request<{ deleted: true }>(`/api/library/history/${id}`, { method: 'DELETE' }),
  clearHistory: () => request<{ cleared: true }>('/api/library/history', { method: 'DELETE' }),
  getReplay: (period: 'all' | 'month' | 'year' = 'all') =>
    request<ReplayResponse>('/api/library/replay', undefined, { period }),

  // Local Audio
  getLocalTracks: () => request<{ tracks: LocalTrackRecord[] }>('/api/local/tracks'),
  uploadLocalTracks: async (files: File[]): Promise<{ tracks: LocalTrackRecord[] }> => {
    const formData = new FormData();
    for (const file of files) {
      formData.append('file', file, file.name);
    }
    return request<{ tracks: LocalTrackRecord[] }>('/api/local/upload', {
      method: 'POST',
      body: formData,
    });
  },
  deleteLocalTrack: (id: string) =>
    request<{ deleted: true; id: string }>(`/api/local/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),
};
