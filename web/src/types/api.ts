export interface ArtistRef {
  name: string;
  browseId: string | null;
}

export interface Track {
  videoId: string; // YouTube 11-char ID OR "local:<uuid>"
  title: string;
  artist: string;
  artists: ArtistRef[];
  album: string | null;
  albumId: string | null;
  durationMs: number;
  durationText: string | null;
  thumbnailUrl: string | null;
  isExplicit: boolean;
  isVideo: boolean;
  source: 'youtube' | 'local';
  localId?: string | null;
  bitrateKbps?: number | null;
  format?: string | null;
}

export type BrowseItemType = 'track' | 'album' | 'artist' | 'playlist' | 'other';

export interface ShelfItem {
  title: string;
  subtitle: string;
  thumbnailUrl: string | null;
  videoId: string | null;
  browseId: string | null;
  browseType: BrowseItemType;
  isVideo: boolean;
  isExplicit: boolean;
  durationMs: number;
  durationText: string | null;
  artistId: string | null;
  albumId: string | null;
}

export interface Shelf {
  id: string;
  title: string;
  subtitle: string | null;
  layout: 'cards' | 'list' | 'video' | 'speedDial';
  items: ShelfItem[];
  moreBrowseId: string | null;
  moreParams: string | null;
}

export interface MoodCategory {
  title: string;
  browseId: string;
  params: string | null;
  colorHex: string;
  thumbnailUrl: string | null;
}

export interface MoodSection {
  title: string;
  items: MoodCategory[];
}

export interface HealthResponse {
  status: string;
  app: string;
  version: string;
  uptimeSeconds: number;
  platform: 'desktop' | 'android' | 'windows' | 'linux' | string;
  localIp?: string | null;
  lanIp?: string | null;
  capabilities?: {
    innertube: boolean;
    pipedFallback: boolean;
    localAudio: boolean;
    apkHub: boolean;
  };
}

export interface HomeResponse {
  shelves: Shelf[];
  continuation: string | null;
}

export interface ExploreResponse {
  editorial: Shelf | null;
  shelves: Shelf[];
  moods: MoodCategory[];
}

export interface ChartCountry {
  code: string;
  name: string;
}

export interface ChartsResponse {
  country: string;
  countries: ChartCountry[];
  shelves: Shelf[];
}

export interface MoodsResponse {
  sections: MoodSection[];
}

export type SearchFilter = 'all' | 'songs' | 'videos' | 'albums' | 'artists' | 'playlists';

export interface SearchResponse {
  query: string;
  filter: SearchFilter;
  topResult: ShelfItem | null;
  tracks: Track[];
  albums: ShelfItem[];
  artists: ShelfItem[];
  playlists: ShelfItem[];
  continuation: string | null;
}

export interface SearchSuggestionsResponse {
  query: string;
  suggestions: string[];
}

export interface BrowseResponse {
  browseId: string;
  type: 'album' | 'artist' | 'playlist' | 'mood' | 'other';
  title: string;
  subtitle: string;
  description: string | null;
  thumbnailUrl: string | null;
  subscriberCount: string | null;
  monthlyListeners: string | null;
  tracks: Track[];
  shelves: Shelf[];
  continuation: string | null;
}

export interface StreamInfo {
  url: string;
  mimeType: string;
  bitrateKbps: number;
  contentLength: number | null;
  loudnessDb: number | null;
  sourceTier: 'android_vr' | 'ios' | 'android_music' | 'web_remix' | 'piped' | 'invidious';
}

export interface TrackResolveResponse {
  track: Track;
  stream: StreamInfo;
  radio: Track[];
}

export interface LyricWord {
  startMs: number;
  endMs: number;
  text: string;
}

export interface LyricLine {
  timeMs: number;
  endTimeMs: number | null;
  text: string;
  words?: LyricWord[];
  alignment: 'start' | 'end';
  isGap: boolean;
}

export interface LyricsResponse {
  found: boolean;
  synced: boolean;
  instrumental: boolean;
  provider: 'lrclib' | 'youtube' | 'embedded' | null;
  lines: LyricLine[];
  plainLyrics: string | null;
}

export interface LyricsTranslateResponse {
  translatedLines: string[];
  sourceLang: string;
  targetLang: string;
  fromCache: boolean;
}

export interface LikesResponse {
  tracks: Track[];
  likedIds: string[];
}

export interface PlaylistSummary {
  id: string;
  name: string;
  description: string;
  coverUrl: string | null;
  trackCount: number;
  totalDurationMs: number;
  createdAt: string;
  updatedAt: string;
}

export interface PlaylistTrackEntry {
  entryId: string;
  position: number;
  addedAt: string;
  track: Track;
}

export interface PlaylistDetail extends PlaylistSummary {
  tracks: PlaylistTrackEntry[];
}

export interface HistoryEntry {
  id: number;
  playedAt: string;
  playedMs: number;
  track: Track;
}

export interface ReplayResponse {
  period: string;
  totalPlays: number;
  totalListeningMs: number;
  uniqueTracks: number;
  uniqueArtists: number;
  streakDays: number;
  /** 0-23 in UTC; left out until something was played. */
  topHour?: number;
  topTracks: Array<{ track: Track; playCount: number; totalMs: number }>;
  topArtists: Array<{
    artist: string;
    artistId: string | null;
    thumbnailUrl: string | null;
    playCount: number;
    totalMs: number;
  }>;
  recentMonths: Array<{ month: string; plays: number; listeningMs: number }>;
}

export interface LocalTrackRecord {
  id: string;
  fileName: string;
  fileSizeBytes: number;
  mimeType: string;
  format: 'MP3' | 'FLAC' | 'WAV' | 'OGG' | 'OPUS' | 'M4A';
  sampleRate: number | null;
  channels: number | null;
  bitrateKbps: number | null;
  hasArt: boolean;
  addedAt: string;
  track: Track;
}

export type ThemeMode = 'dark' | 'light' | 'system';
export type AccentKey =
  | 'celadon'
  | 'crimson'
  | 'amber'
  | 'emerald'
  | 'cyan'
  | 'azure'
  | 'indigo'
  | 'violet'
  | 'rose';
export type LanguageCode = 'th' | 'en';
export type EqMode = 'manual' | 'tone';
export type AudioQuality = 'auto' | 'low' | 'standard' | 'high';

export interface AppSettings {
  theme: ThemeMode;
  accent: AccentKey;
  language: LanguageCode;
  eqEnabled: boolean;
  eqMode: EqMode;
  eqPreset: string;
  eqBands: number[];
  eqToneX: number;
  eqToneY: number;
  eqFocused: boolean;
  eqBalance: number;
  eqLimiterEnabled: boolean;
  playbackSpeed: number;
  crossfadeSeconds: number;
  audioQuality: AudioQuality;
  liquidGlass: boolean;
  reduceMotion: boolean;
  lyricsTranslationLang: string;
}

export interface ApkInfoResponse {
  available: boolean;
  version: string;
  versionCode: number;
  fileName: string | null;
  sizeBytes: number | null;
  sha256: string | null;
  builtAt: string | null;
  minSdk: number;
  targetSdk: number;
  abis: string[];
  downloadUrl: string;
}

export interface SwirlPalette {
  swirlColors: [string, string, string, string];
  swirlRgb: number[];
  accentDark: string;
  accentLight: string;
  backgroundDark: string;
  backgroundLight: string;
  washDark: string;
  washLight: string;
  playerTextTint: string;
  topLuminance: number;
  rim: { topLeft: string; middle: string; bottomRight: string };
}

export interface ApiErrorEnvelope {
  error: {
    code: string;
    message: string;
    retryable: boolean;
  };
}
