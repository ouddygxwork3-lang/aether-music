import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from 'react';
import { api } from '../api/client';
import { triggerHaptic } from '../bridge/android';
import type {
  HistoryEntry,
  LocalTrackRecord,
  PlaylistDetail,
  PlaylistSummary,
  Track,
} from '../types/api';

export interface ToastItem {
  id: number;
  message: string;
  tone?: 'default' | 'success' | 'error';
}

interface LibraryContextValue {
  likedTracks: Track[];
  likedIds: Set<string>;
  playlists: PlaylistSummary[];
  history: HistoryEntry[];
  localTracks: LocalTrackRecord[];
  loading: boolean;
  isLiked: (videoId: string) => boolean;
  toggleLike: (track: Track) => Promise<void>;
  refreshAll: () => Promise<void>;
  refreshPlaylists: () => Promise<void>;
  refreshLocalTracks: () => Promise<void>;
  refreshHistory: () => Promise<void>;
  createPlaylist: (name: string, description?: string, tracks?: Track[]) => Promise<PlaylistDetail>;
  deletePlaylist: (id: string) => Promise<void>;
  addTracksToPlaylist: (playlistId: string, tracks: Track[]) => Promise<void>;
  uploadLocalFiles: (files: File[]) => Promise<LocalTrackRecord[]>;
  deleteLocalTrack: (id: string) => Promise<void>;
  clearHistory: () => Promise<void>;
  removeFromHistory: (id: number) => Promise<void>;
  /** Resolves to the id of the new entry, or null if it could not be saved. */
  recordHistory: (track: Track, playedMs: number) => Promise<number | null>;

  // Global modals & toasts
  playlistPickerTrack: Track | null;
  openPlaylistPicker: (track: Track) => void;
  closePlaylistPicker: () => void;
  downloadModalOpen: boolean;
  setDownloadModalOpen: (open: boolean) => void;
  toasts: ToastItem[];
  showToast: (message: string, tone?: 'default' | 'success' | 'error') => void;
}

const LibraryContext = createContext<LibraryContextValue | null>(null);

export const LibraryProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [likedTracks, setLikedTracks] = useState<Track[]>([]);
  const [likedIds, setLikedIds] = useState<Set<string>>(() => new Set());
  const [playlists, setPlaylists] = useState<PlaylistSummary[]>([]);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [localTracks, setLocalTracks] = useState<LocalTrackRecord[]>([]);
  const [loading, setLoading] = useState<boolean>(false);

  const [playlistPickerTrack, setPlaylistPickerTrack] = useState<Track | null>(null);
  const [downloadModalOpen, setDownloadModalOpen] = useState<boolean>(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const showToast = useCallback((message: string, tone: 'default' | 'success' | 'error' = 'default') => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 3200);
  }, []);

  const refreshLikes = useCallback(async () => {
    try {
      const res = await api.getLikes();
      setLikedTracks(res.tracks ?? []);
      setLikedIds(new Set(res.likedIds ?? res.tracks.map((t) => t.videoId)));
    } catch {
      // keep existing state
    }
  }, []);

  const refreshPlaylists = useCallback(async () => {
    try {
      const res = await api.getPlaylists();
      setPlaylists(res.playlists ?? []);
    } catch {
      // ignore
    }
  }, []);

  const refreshHistory = useCallback(async () => {
    try {
      const res = await api.getHistory(120);
      setHistory(res.entries ?? []);
    } catch {
      // ignore
    }
  }, []);

  const refreshLocalTracks = useCallback(async () => {
    try {
      const res = await api.getLocalTracks();
      setLocalTracks(res.tracks ?? []);
    } catch {
      // ignore
    }
  }, []);

  const refreshAll = useCallback(async () => {
    setLoading(true);
    await Promise.allSettled([
      refreshLikes(),
      refreshPlaylists(),
      refreshHistory(),
      refreshLocalTracks(),
    ]);
    setLoading(false);
  }, [refreshLikes, refreshPlaylists, refreshHistory, refreshLocalTracks]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const isLiked = useCallback((videoId: string) => likedIds.has(videoId), [likedIds]);

  const toggleLike = useCallback(
    async (track: Track) => {
      triggerHaptic('toggle');
      const currentlyLiked = likedIds.has(track.videoId);
      // Optimistic update
      setLikedIds((prev) => {
        const next = new Set(prev);
        if (currentlyLiked) next.delete(track.videoId);
        else next.add(track.videoId);
        return next;
      });
      setLikedTracks((prev) =>
        currentlyLiked
          ? prev.filter((t) => t.videoId !== track.videoId)
          : [track, ...prev.filter((t) => t.videoId !== track.videoId)]
      );

      try {
        if (currentlyLiked) {
          await api.unlikeTrack(track.videoId);
        } else {
          await api.likeTrack(track);
        }
      } catch {
        // revert on error
        void refreshLikes();
      }
    },
    [likedIds, refreshLikes]
  );

  const createPlaylist = useCallback(
    async (name: string, description = '', tracks?: Track[]) => {
      const res = await api.createPlaylist(name, description, tracks);
      await refreshPlaylists();
      return res.playlist;
    },
    [refreshPlaylists]
  );

  const deletePlaylist = useCallback(
    async (id: string) => {
      await api.deletePlaylist(id);
      setPlaylists((prev) => prev.filter((p) => p.id !== id));
    },
    []
  );

  const addTracksToPlaylist = useCallback(
    async (playlistId: string, tracks: Track[]) => {
      await api.addTracksToPlaylist(playlistId, tracks);
      await refreshPlaylists();
    },
    [refreshPlaylists]
  );

  const uploadLocalFiles = useCallback(
    async (files: File[]) => {
      const res = await api.uploadLocalTracks(files);
      await refreshLocalTracks();
      return res.tracks;
    },
    [refreshLocalTracks]
  );

  const deleteLocalTrack = useCallback(async (id: string) => {
    await api.deleteLocalTrack(id);
    setLocalTracks((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const clearHistory = useCallback(async () => {
    await api.clearHistory();
    setHistory([]);
  }, []);

  const removeFromHistory = useCallback(
    async (id: number) => {
      setHistory((prev) => prev.filter((entry) => entry.id !== id));
      try {
        await api.deleteHistoryEntry(id);
      } finally {
        await refreshHistory();
      }
    },
    [refreshHistory]
  );

  const recordHistory = useCallback(
    async (track: Track, playedMs: number) => {
      try {
        const { id } = await api.recordHistory(track, playedMs);
        void refreshHistory();
        return id;
      } catch {
        return null; // non-fatal
      }
    },
    [refreshHistory]
  );

  const openPlaylistPicker = useCallback((track: Track) => {
    setPlaylistPickerTrack(track);
  }, []);

  const closePlaylistPicker = useCallback(() => {
    setPlaylistPickerTrack(null);
  }, []);

  const value = useMemo<LibraryContextValue>(
    () => ({
      likedTracks,
      likedIds,
      playlists,
      history,
      localTracks,
      loading,
      isLiked,
      toggleLike,
      refreshAll,
      refreshPlaylists,
      refreshLocalTracks,
      refreshHistory,
      createPlaylist,
      deletePlaylist,
      addTracksToPlaylist,
      uploadLocalFiles,
      deleteLocalTrack,
      clearHistory,
      removeFromHistory,
      recordHistory,
      playlistPickerTrack,
      openPlaylistPicker,
      closePlaylistPicker,
      downloadModalOpen,
      setDownloadModalOpen,
      toasts,
      showToast,
    }),
    [
      likedTracks,
      likedIds,
      playlists,
      history,
      localTracks,
      loading,
      isLiked,
      toggleLike,
      refreshAll,
      refreshPlaylists,
      refreshLocalTracks,
      refreshHistory,
      createPlaylist,
      deletePlaylist,
      addTracksToPlaylist,
      uploadLocalFiles,
      deleteLocalTrack,
      clearHistory,
      removeFromHistory,
      recordHistory,
      playlistPickerTrack,
      openPlaylistPicker,
      closePlaylistPicker,
      downloadModalOpen,
      toasts,
      showToast,
    ]
  );

  return <LibraryContext.Provider value={value}>{children}</LibraryContext.Provider>;
};

export function useLibrary(): LibraryContextValue {
  const ctx = useContext(LibraryContext);
  if (!ctx) throw new Error('useLibrary must be used inside LibraryProvider');
  return ctx;
}
