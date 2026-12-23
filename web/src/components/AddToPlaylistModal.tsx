import React, { useState } from 'react';
import { X, Plus, ListMusic, Check } from 'lucide-react';
import { useLibrary } from '../store/LibraryContext';
import { useSettings } from '../store/SettingsContext';
import { ArtworkImage } from './ArtworkImage';

export const AddToPlaylistModal: React.FC = () => {
  const {
    playlistPickerTrack,
    closePlaylistPicker,
    playlists,
    addTracksToPlaylist,
    createPlaylist,
    showToast,
  } = useLibrary();
  const { t } = useSettings();
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState('');
  const [busyId, setBusyId] = useState<string | null>(null);

  if (!playlistPickerTrack) return null;

  const handleAdd = async (playlistId: string, playlistName: string) => {
    setBusyId(playlistId);
    try {
      await addTracksToPlaylist(playlistId, [playlistPickerTrack]);
      showToast(`${playlistPickerTrack.title} → ${playlistName}`, 'success');
      closePlaylistPicker();
    } catch {
      showToast('Failed to add track', 'error');
    } finally {
      setBusyId(null);
    }
  };

  const handleCreateAndAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newName.trim();
    if (!trimmed) return;
    setBusyId('new');
    try {
      await createPlaylist(trimmed, '', [playlistPickerTrack]);
      showToast(`${playlistPickerTrack.title} → ${trimmed}`, 'success');
      setNewName('');
      setCreating(false);
      closePlaylistPicker();
    } catch {
      showToast('Failed to create playlist', 'error');
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div
      className="fixed inset-0 z-[80] flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm"
      onClick={closePlaylistPicker}
    >
      <div
        className="w-full max-w-md rounded-[24px] glass-elevated p-5 space-y-4"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-lg font-bold">{t('player.addToPlaylist')}</h3>
          <button
            type="button"
            onClick={closePlaylistPicker}
            className="p-2 rounded-full hover:bg-[var(--glass-pill-active)]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex items-center gap-3 p-2.5 rounded-[14px] bg-[var(--bg-surface-2)]/80">
          <ArtworkImage
            src={playlistPickerTrack.thumbnailUrl}
            alt={playlistPickerTrack.title}
            sizeHint={160}
            rounded="xs"
            className="w-11 h-11"
          />
          <div className="min-w-0">
            <p className="font-semibold text-sm truncate">{playlistPickerTrack.title}</p>
            <p className="text-xs text-[var(--text-secondary)] truncate">
              {playlistPickerTrack.artist}
            </p>
          </div>
        </div>

        {creating ? (
          <form onSubmit={handleCreateAndAdd} className="space-y-3">
            <input
              type="text"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder={t('library.playlistName')}
              autoFocus
              className="w-full px-3.5 py-2.5 rounded-[12px] bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] text-sm outline-none focus:border-[var(--accent)]"
            />
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setCreating(false)}
                className="px-4 py-2 rounded-full text-sm font-medium bg-[var(--bg-surface-2)]"
              >
                {t('common.cancel')}
              </button>
              <button
                type="submit"
                disabled={!newName.trim() || busyId === 'new'}
                className="px-4 py-2 rounded-full text-sm font-semibold bg-[var(--accent)] text-[var(--on-accent)] disabled:opacity-50"
              >
                {t('common.create')}
              </button>
            </div>
          </form>
        ) : (
          <button
            type="button"
            onClick={() => setCreating(true)}
            className="w-full flex items-center gap-3 px-3.5 py-3 rounded-[14px] bg-[var(--accent-soft)] text-[var(--accent)] font-semibold text-sm hover:opacity-90 transition-opacity"
          >
            <Plus className="w-4 h-4" />
            <span>{t('library.newPlaylist')}</span>
          </button>
        )}

        <div className="max-h-64 overflow-y-auto space-y-1.5">
          {playlists.length === 0 ? (
            <p className="text-center text-sm text-[var(--text-muted)] py-6">
              {t('library.emptyPlaylists')}
            </p>
          ) : (
            playlists.map((pl) => (
              <button
                key={pl.id}
                type="button"
                disabled={busyId === pl.id}
                onClick={() => void handleAdd(pl.id, pl.name)}
                className="w-full flex items-center justify-between gap-3 p-2.5 rounded-[14px] hover:bg-[var(--glass-pill-active)] text-left transition-colors"
              >
                <div className="flex items-center gap-3 min-w-0">
                  {pl.coverUrl ? (
                    <ArtworkImage
                      src={pl.coverUrl}
                      alt={pl.name}
                      sizeHint={160}
                      rounded="xs"
                      className="w-10 h-10"
                    />
                  ) : (
                    <div className="w-10 h-10 rounded-[8px] bg-[var(--bg-surface-2)] flex items-center justify-center shrink-0">
                      <ListMusic className="w-5 h-5 text-[var(--text-muted)]" />
                    </div>
                  )}
                  <div className="min-w-0">
                    <p className="font-semibold text-sm truncate">{pl.name}</p>
                    <p className="text-xs text-[var(--text-muted)]">
                      {pl.trackCount} {t('library.tracksCount')}
                    </p>
                  </div>
                </div>
                {busyId === pl.id && <Check className="w-4 h-4 text-[var(--accent)]" />}
              </button>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
