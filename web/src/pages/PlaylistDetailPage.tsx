import React, { useEffect, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import {
  ArrowLeft,
  Play,
  Shuffle,
  Download,
  Pencil,
  Trash2,
  ArrowUp,
  ArrowDown,
  ListMusic,
  Check,
  X,
} from 'lucide-react';
import { api } from '../api/client';
import type { PlaylistDetail } from '../types/api';
import { usePlayer } from '../store/PlayerContext';
import { useLibrary } from '../store/LibraryContext';
import { useSettings } from '../store/SettingsContext';
import { ArtworkImage } from '../components/ArtworkImage';
import { PlaylistExportLink } from '../components/PlaylistExportLink';
import { TrackRow } from '../components/TrackRow';
import { formatDuration } from '../lib/format';

export const PlaylistDetailPage: React.FC = () => {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { playTrack } = usePlayer();
  const { deletePlaylist, refreshPlaylists, showToast } = useLibrary();
  const { t } = useSettings();

  const [playlist, setPlaylist] = useState<PlaylistDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [editing, setEditing] = useState(false);
  const [editName, setEditName] = useState('');
  const [editDesc, setEditDesc] = useState('');

  const load = async () => {
    if (!id) return;
    setLoading(true);
    try {
      const res = await api.getPlaylist(id);
      setPlaylist(res.playlist);
      setEditName(res.playlist.name);
      setEditDesc(res.playlist.description || '');
    } catch {
      setPlaylist(null);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
  }, [id]);

  if (loading) {
    return <p className="py-16 text-center text-sm text-[var(--text-secondary)]">{t('common.loading')}</p>;
  }

  if (!playlist) {
    return (
      <div className="py-16 text-center space-y-3">
        <p className="text-sm text-[var(--text-secondary)]">Playlist not found</p>
        <button
          type="button"
          onClick={() => navigate('/library')}
          className="px-4 py-2 rounded-full bg-[var(--bg-surface-2)] text-sm font-semibold"
        >
          {t('nav.library')}
        </button>
      </div>
    );
  }

  const tracks = playlist.tracks.map((e) => e.track);

  const handleSaveEdit = async () => {
    if (!editName.trim()) return;
    try {
      const res = await api.updatePlaylist(playlist.id, {
        name: editName.trim(),
        description: editDesc.trim(),
      });
      setPlaylist(res.playlist);
      setEditing(false);
      await refreshPlaylists();
      showToast(t('common.save'), 'success');
    } catch {
      showToast('Failed to update playlist', 'error');
    }
  };

  const handleDelete = async () => {
    await deletePlaylist(playlist.id);
    showToast(t('common.delete'), 'success');
    navigate('/library');
  };

  const handleRemoveTrack = async (entryId: string) => {
    try {
      const res = await api.removeTrackFromPlaylist(playlist.id, entryId);
      setPlaylist(res.playlist);
      await refreshPlaylists();
    } catch {
      showToast('Failed to remove track', 'error');
    }
  };

  const handleMove = async (idx: number, delta: -1 | 1) => {
    const target = idx + delta;
    if (target < 0 || target >= playlist.tracks.length) return;
    const copy = [...playlist.tracks];
    [copy[idx], copy[target]] = [copy[target], copy[idx]];
    setPlaylist({ ...playlist, tracks: copy });
    try {
      const res = await api.reorderPlaylistTracks(
        playlist.id,
        copy.map((e) => e.entryId)
      );
      setPlaylist(res.playlist);
    } catch {
      void load();
    }
  };

  return (
    <div className="space-y-6 pb-8">
      <div className="rounded-[28px] glass-surface p-6 sm:p-8 space-y-5">
        <button
          type="button"
          onClick={() => navigate('/library')}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold"
        >
          <ArrowLeft className="w-4 h-4" />
          <span>{t('nav.library')}</span>
        </button>

        <div className="flex flex-col sm:flex-row items-center sm:items-end gap-6">
          {playlist.coverUrl ? (
            <ArtworkImage
              src={playlist.coverUrl}
              alt={playlist.name}
              sizeHint={480}
              rounded="lg"
              className="w-44 h-44 shadow-2xl"
            />
          ) : (
            <div className="w-44 h-44 rounded-[20px] bg-gradient-to-br from-[var(--accent-soft)] to-[var(--bg-surface-2)] flex items-center justify-center shadow-xl">
              <ListMusic className="w-16 h-16 text-[var(--accent)]" />
            </div>
          )}

          <div className="flex-1 min-w-0 text-center sm:text-left space-y-3">
            {editing ? (
              <div className="space-y-2.5 max-w-md">
                <input
                  type="text"
                  value={editName}
                  onChange={(e) => setEditName(e.target.value)}
                  className="w-full px-3.5 py-2 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-lg font-bold outline-none focus:border-[var(--accent)]"
                />
                <input
                  type="text"
                  value={editDesc}
                  onChange={(e) => setEditDesc(e.target.value)}
                  placeholder={t('library.playlistDesc')}
                  className="w-full px-3.5 py-2 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm outline-none focus:border-[var(--accent)]"
                />
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() => void handleSaveEdit()}
                    className="inline-flex items-center gap-1 px-4 py-1.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-xs font-bold"
                  >
                    <Check className="w-3.5 h-3.5" /> {t('common.save')}
                  </button>
                  <button
                    type="button"
                    onClick={() => setEditing(false)}
                    className="inline-flex items-center gap-1 px-4 py-1.5 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold"
                  >
                    <X className="w-3.5 h-3.5" /> {t('common.cancel')}
                  </button>
                </div>
              </div>
            ) : (
              <>
                <h1 className="text-3xl sm:text-4xl font-extrabold tracking-[-0.025em]">
                  {playlist.name}
                </h1>
                {playlist.description && (
                  <p className="text-sm text-[var(--text-secondary)]">{playlist.description}</p>
                )}
                <p className="text-xs text-[var(--text-muted)] font-semibold">
                  {playlist.trackCount} {t('library.tracksCount')} ·{' '}
                  {formatDuration(playlist.totalDurationMs)}
                </p>
              </>
            )}

            <div className="flex flex-wrap items-center justify-center sm:justify-start gap-2 pt-1">
              {tracks.length > 0 && (
                <>
                  <button
                    type="button"
                    onClick={() => void playTrack(tracks[0], tracks, 0)}
                    className="inline-flex items-center gap-2 px-5 py-2.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-sm font-bold shadow-lg press-card"
                  >
                    <Play className="w-4 h-4 fill-current" />
                    <span>{t('player.playAll')}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      const sh = [...tracks].sort(() => Math.random() - 0.5);
                      void playTrack(sh[0], sh, 0);
                    }}
                    className="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-[var(--bg-surface-2)] text-sm font-semibold press-card"
                  >
                    <Shuffle className="w-4 h-4" />
                    <span>{t('player.shuffle')}</span>
                  </button>
                </>
              )}

              <PlaylistExportLink
                playlist={playlist}
                format="json"
                className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold hover:bg-[var(--bg-surface-3)]"
              >
                <Download className="w-3.5 h-3.5" />
                <span>{t('library.exportJson')}</span>
              </PlaylistExportLink>

              <PlaylistExportLink
                playlist={playlist}
                format="m3u8"
                className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-full bg-[var(--bg-surface-2)] text-xs font-semibold hover:bg-[var(--bg-surface-3)]"
              >
                <Download className="w-3.5 h-3.5" />
                <span>{t('library.exportM3u8')}</span>
              </PlaylistExportLink>

              <button
                type="button"
                onClick={() => setEditing(true)}
                className="p-2 rounded-full bg-[var(--bg-surface-2)] hover:bg-[var(--bg-surface-3)]"
                title={t('library.rename')}
              >
                <Pencil className="w-4 h-4" />
              </button>

              <button
                type="button"
                onClick={() => void handleDelete()}
                className="p-2 rounded-full bg-[var(--error)]/15 text-[var(--error)] hover:bg-[var(--error)]/25"
                title={t('common.delete')}
              >
                <Trash2 className="w-4 h-4" />
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Tracks with reorder arrows */}
      <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-2 space-y-1">
        {playlist.tracks.length === 0 ? (
          <p className="text-center text-sm text-[var(--text-muted)] py-12">
            No tracks in this playlist yet.
          </p>
        ) : (
          playlist.tracks.map((entry, idx) => (
            <div key={entry.entryId} className="flex items-center gap-1">
              <div className="flex flex-col shrink-0">
                <button
                  type="button"
                  disabled={idx === 0}
                  onClick={() => void handleMove(idx, -1)}
                  className="p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)] disabled:opacity-25"
                  aria-label="Move track up"
                >
                  <ArrowUp className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  disabled={idx === playlist.tracks.length - 1}
                  onClick={() => void handleMove(idx, 1)}
                  className="p-1 text-[var(--text-muted)] hover:text-[var(--text-primary)] disabled:opacity-25"
                  aria-label="Move track down"
                >
                  <ArrowDown className="w-3.5 h-3.5" />
                </button>
              </div>
              <div className="flex-1 min-w-0">
                <TrackRow
                  track={entry.track}
                  index={idx}
                  showIndex
                  onPlay={() => void playTrack(entry.track, tracks, idx)}
                  onRemove={() => void handleRemoveTrack(entry.entryId)}
                />
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
