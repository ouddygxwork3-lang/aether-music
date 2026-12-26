import React, { useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Heart,
  ListMusic,
  HardDrive,
  Clock,
  Sparkles,
  Plus,
  Upload,
  Play,
  Shuffle,
  Trash2,
  Download,
  ArrowRight,
  FileUp,
} from 'lucide-react';
import { api } from '../api/client';
import { useLibrary } from '../store/LibraryContext';
import { usePlayer } from '../store/PlayerContext';
import { useSettings } from '../store/SettingsContext';
import { TrackRow } from '../components/TrackRow';
import { ArtworkImage } from '../components/ArtworkImage';
import { PlaylistExportLink } from '../components/PlaylistExportLink';
import { formatBytes, formatDuration, formatRelativeDate } from '../lib/format';

type LibraryTab = 'likes' | 'playlists' | 'local' | 'history';

export const LibraryPage: React.FC = () => {
  const {
    likedTracks,
    playlists,
    localTracks,
    history,
    createPlaylist,
    refreshPlaylists,
    uploadLocalFiles,
    deleteLocalTrack,
    clearHistory,
    removeFromHistory,
    showToast,
  } = useLibrary();
  const { playTrack } = usePlayer();
  const { settings, t } = useSettings();
  const navigate = useNavigate();

  const [tab, setTab] = useState<LibraryTab>('likes');
  const [creating, setCreating] = useState(false);
  const [plName, setPlName] = useState('');
  const [plDesc, setPlDesc] = useState('');
  const [uploading, setUploading] = useState(false);

  const importInputRef = useRef<HTMLInputElement | null>(null);
  const localInputRef = useRef<HTMLInputElement | null>(null);

  const handleCreatePlaylist = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!plName.trim()) return;
    try {
      const created = await createPlaylist(plName.trim(), plDesc.trim());
      setPlName('');
      setPlDesc('');
      setCreating(false);
      showToast(`${created.name}`, 'success');
      navigate(`/playlist/${encodeURIComponent(created.id)}`);
    } catch {
      showToast('Failed to create playlist', 'error');
    }
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    const isM3u = file.name.toLowerCase().endsWith('.m3u8') || file.name.toLowerCase().endsWith('.m3u');
    try {
      const content = await file.text();
      const baseName = file.name.replace(/\.(rinoto\.json|aether\.json|json|m3u8|m3u)$/i, '');
      const res = await api.importPlaylist(isM3u ? 'm3u8' : 'json', content, baseName);
      await refreshPlaylists();
      showToast(`${t('library.importSuccess')} (${res.importedCount})`, 'success');
    } catch {
      showToast('Failed to import playlist', 'error');
    }
  };

  const handleLocalUpload = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    setUploading(true);
    try {
      const uploaded = await uploadLocalFiles(Array.from(files));
      showToast(`Uploaded ${uploaded.length} audio file(s)`, 'success');
    } catch (err) {
      showToast(err instanceof Error ? err.message : 'Upload failed', 'error');
    } finally {
      setUploading(false);
    }
  };

  const localTrackItems = localTracks.map((r) => r.track);

  return (
    <div className="space-y-7 pb-8">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <h1 className="text-3xl sm:text-[34px] font-extrabold tracking-[-0.025em]">
          {t('library.title')}
        </h1>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => importInputRef.current?.click()}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs font-semibold hover:bg-[var(--bg-surface-2)] press-card"
          >
            <FileUp className="w-3.5 h-3.5 text-[var(--accent)]" />
            <span>{t('library.import')}</span>
          </button>
          <input
            ref={importInputRef}
            type="file"
            accept=".json,.m3u8,.m3u"
            onChange={(e) => void handleImportFile(e)}
            className="hidden"
          />

          <button
            type="button"
            onClick={() => {
              setTab('playlists');
              setCreating(true);
            }}
            className="inline-flex items-center gap-1.5 px-4 py-2 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold shadow-md press-card"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>{t('library.newPlaylist')}</span>
          </button>
        </div>
      </div>

      {/* Quick Feature Cards: Replay Stories & Local Audio Hub */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
        <button
          type="button"
          onClick={() => navigate('/replay')}
          className="group relative overflow-hidden rounded-[22px] p-5 glass-surface text-left flex items-center justify-between press-card"
        >
          <div className="flex items-center gap-3.5">
            <div className="w-12 h-12 rounded-[14px] bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center">
              <Sparkles className="w-6 h-6" />
            </div>
            <div>
              <p className="font-bold text-base">{t('replay.title')}</p>
              <p className="text-xs text-[var(--text-secondary)]">{t('replay.subtitle')}</p>
            </div>
          </div>
          <ArrowRight className="w-4 h-4 text-[var(--text-muted)] group-hover:translate-x-1 transition-transform" />
        </button>

        <button
          type="button"
          onClick={() => navigate('/local')}
          className="group relative overflow-hidden rounded-[22px] p-5 glass-surface text-left flex items-center justify-between press-card"
        >
          <div className="flex items-center gap-3.5">
            <div className="w-12 h-12 rounded-[14px] bg-[#30D158]/15 text-[#30D158] flex items-center justify-center">
              <HardDrive className="w-6 h-6" />
            </div>
            <div>
              <p className="font-bold text-base">{t('local.title')}</p>
              <p className="text-xs text-[var(--text-secondary)]">
                {localTracks.length} {t('library.tracksCount')} · FLAC / MP3 / WAV / OGG / OPUS / M4A
              </p>
            </div>
          </div>
          <ArrowRight className="w-4 h-4 text-[var(--text-muted)] group-hover:translate-x-1 transition-transform" />
        </button>
      </div>

      {/* Segmented Liquid Glass Tabs */}
      <div className="flex items-center gap-2 overflow-x-auto no-scrollbar pb-1">
        {(
          [
            { id: 'likes', label: t('library.likes'), count: likedTracks.length, icon: Heart },
            { id: 'playlists', label: t('library.playlists'), count: playlists.length, icon: ListMusic },
            { id: 'local', label: t('nav.local'), count: localTracks.length, icon: HardDrive },
            { id: 'history', label: t('library.history'), count: history.length, icon: Clock },
          ] as const
        ).map(({ id, label, count, icon: Icon }) => {
          const active = tab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className={`inline-flex items-center gap-2 px-4 py-2 rounded-full text-xs sm:text-sm font-bold shrink-0 transition-all press-card ${
                active
                  ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow-md'
                  : 'bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              <Icon className="w-4 h-4" />
              <span>{label}</span>
              <span className="opacity-75 text-xs tabular-nums">({count})</span>
            </button>
          );
        })}
      </div>

      {/* TAB 1: LIKED SONGS */}
      {tab === 'likes' && (
        <div className="space-y-4">
          {likedTracks.length > 0 && (
            <div className="flex items-center gap-2.5">
              <button
                type="button"
                onClick={() => void playTrack(likedTracks[0], likedTracks, 0)}
                className="inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-sm font-bold shadow press-card"
              >
                <Play className="w-4 h-4 fill-current" />
                <span>{t('player.playAll')}</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  const sh = [...likedTracks].sort(() => Math.random() - 0.5);
                  void playTrack(sh[0], sh, 0);
                }}
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-sm font-semibold press-card"
              >
                <Shuffle className="w-4 h-4" />
                <span>{t('player.shuffle')}</span>
              </button>
            </div>
          )}

          {likedTracks.length === 0 ? (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] py-14 text-center text-sm text-[var(--text-muted)]">
              {t('library.emptyLikes')}
            </div>
          ) : (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-2 space-y-0.5">
              {likedTracks.map((tr, i) => (
                <TrackRow
                  key={tr.videoId}
                  track={tr}
                  index={i}
                  showIndex
                  onPlay={() => void playTrack(tr, likedTracks, i)}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 2: CUSTOM PLAYLISTS */}
      {tab === 'playlists' && (
        <div className="space-y-4">
          {creating && (
            <form
              onSubmit={(e) => void handleCreatePlaylist(e)}
              className="rounded-[22px] glass-surface p-5 space-y-3 max-w-lg"
            >
              <h3 className="font-bold text-base">{t('library.newPlaylist')}</h3>
              <input
                type="text"
                value={plName}
                onChange={(e) => setPlName(e.target.value)}
                placeholder={t('library.playlistName')}
                autoFocus
                className="w-full px-3.5 py-2.5 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm outline-none focus:border-[var(--accent)]"
              />
              <input
                type="text"
                value={plDesc}
                onChange={(e) => setPlDesc(e.target.value)}
                placeholder={t('library.playlistDesc')}
                className="w-full px-3.5 py-2.5 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm outline-none focus:border-[var(--accent)]"
              />
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setCreating(false)}
                  className="px-4 py-2 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold"
                >
                  {t('common.cancel')}
                </button>
                <button
                  type="submit"
                  disabled={!plName.trim()}
                  className="px-5 py-2 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold disabled:opacity-50"
                >
                  {t('common.create')}
                </button>
              </div>
            </form>
          )}

          {playlists.length === 0 ? (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] py-14 text-center text-sm text-[var(--text-muted)]">
              {t('library.emptyPlaylists')}
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
              {playlists.map((pl) => (
                <div
                  key={pl.id}
                  onClick={() => navigate(`/playlist/${encodeURIComponent(pl.id)}`)}
                  className="group rounded-[22px] glass-card p-4 cursor-pointer flex flex-col justify-between gap-4 press-card"
                >
                  <div className="flex items-center gap-3.5">
                    {pl.coverUrl ? (
                      <ArtworkImage
                        src={pl.coverUrl}
                        alt={pl.name}
                        sizeHint={160}
                        rounded="sm"
                        className="w-16 h-16 shadow"
                      />
                    ) : (
                      <div className="w-16 h-16 rounded-[12px] bg-[var(--accent-soft)] flex items-center justify-center shrink-0">
                        <ListMusic className="w-7 h-7 text-[var(--accent)]" />
                      </div>
                    )}
                    <div className="min-w-0">
                      <h3 className="font-bold text-base truncate">{pl.name}</h3>
                      {pl.description && (
                        <p className="text-xs text-[var(--text-secondary)] truncate">
                          {pl.description}
                        </p>
                      )}
                      <p className="text-xs text-[var(--text-muted)] mt-1">
                        {pl.trackCount} {t('library.tracksCount')} ·{' '}
                        {formatDuration(pl.totalDurationMs)}
                      </p>
                    </div>
                  </div>

                  <div
                    className="flex items-center gap-2 pt-2 border-t border-[var(--border-subtle)]"
                    onClick={(e) => e.stopPropagation()}
                  >
                    <PlaylistExportLink
                      playlist={pl}
                      format="json"
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full bg-[var(--bg-surface-2)] text-[11px] font-semibold hover:bg-[var(--bg-surface-3)]"
                    >
                      <Download className="w-3 h-3" /> JSON
                    </PlaylistExportLink>
                    <PlaylistExportLink
                      playlist={pl}
                      format="m3u8"
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full bg-[var(--bg-surface-2)] text-[11px] font-semibold hover:bg-[var(--bg-surface-3)]"
                    >
                      <Download className="w-3 h-3" /> M3U8
                    </PlaylistExportLink>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 3: LOCAL AUDIO FILES */}
      {tab === 'local' && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <button
              type="button"
              disabled={uploading}
              onClick={() => localInputRef.current?.click()}
              className="inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-sm font-bold shadow press-card disabled:opacity-50"
            >
              <Upload className="w-4 h-4" />
              <span>{uploading ? t('local.uploading') : t('local.selectFiles')}</span>
            </button>
            <input
              ref={localInputRef}
              type="file"
              multiple
              accept=".mp3,.flac,.wav,.ogg,.opus,.m4a,audio/*"
              onChange={(e) => {
                void handleLocalUpload(e.target.files);
                e.target.value = '';
              }}
              className="hidden"
            />
          </div>

          {localTracks.length === 0 ? (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] py-14 text-center text-sm text-[var(--text-muted)]">
              {t('local.empty')}
            </div>
          ) : (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-2 space-y-0.5">
              {localTracks.map((rec, i) => (
                <TrackRow
                  key={rec.id}
                  track={rec.track}
                  index={i}
                  showIndex
                  extraMeta={[
                    rec.sampleRate ? `${(rec.sampleRate / 1000).toFixed(1)}kHz` : null,
                    rec.bitrateKbps ? `${rec.bitrateKbps}kbps` : null,
                    formatBytes(rec.fileSizeBytes),
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                  onPlay={() => void playTrack(rec.track, localTrackItems, i)}
                  onRemove={() => void deleteLocalTrack(rec.id)}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 4: PLAY HISTORY */}
      {tab === 'history' && (
        <div className="space-y-4">
          {history.length > 0 && (
            <div className="flex justify-end">
              <button
                type="button"
                onClick={() => void clearHistory()}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-[var(--error)]/12 text-[var(--error)] text-xs font-bold hover:bg-[var(--error)]/20"
              >
                <Trash2 className="w-3.5 h-3.5" />
                <span>{t('library.clearHistory')}</span>
              </button>
            </div>
          )}

          {history.length === 0 ? (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] py-14 text-center text-sm text-[var(--text-muted)]">
              {t('library.emptyHistory')}
            </div>
          ) : (
            <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-2 space-y-0.5">
              {history.map((entry, idx) => (
                <TrackRow
                  key={entry.id}
                  track={entry.track}
                  extraMeta={formatRelativeDate(entry.playedAt, settings.language)}
                  onPlay={() =>
                    void playTrack(
                      entry.track,
                      history.map((h) => h.track),
                      idx
                    )
                  }
                  onRemove={() =>
                    void removeFromHistory(entry.id).catch(() =>
                      showToast(t('library.removeFromHistoryFailed'), 'error')
                    )
                  }
                  removeLabel={t('library.removeFromHistory')}
                />
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
