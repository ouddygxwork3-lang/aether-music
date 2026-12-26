import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { api, artworkProxyUrl, trackStreamUrl } from '../api/client';
import { audioEngine } from '../audio/engine';
import {
  getAbsoluteOriginForBridge,
  isAndroidNative,
  pushNativeMetadata,
  pushNativePlaybackState,
  setNativeTransitioning,
  subscribeNativeMediaActions,
  triggerHaptic,
} from '../bridge/android';
import { Listen } from '../lib/listen';
import { DEFAULT_SWIRL_PALETTE, extractPaletteFromImageUrl } from '../lib/wasmDsp';
import type {
  AudioQuality,
  StreamInfo,
  SwirlPalette,
  Track,
  TrackResolveResponse,
} from '../types/api';
import { useLibrary } from './LibraryContext';
import { useSettings } from './SettingsContext';

export type RepeatMode = 'off' | 'all' | 'one';
export type SleepTimerMode = 'off' | '15' | '30' | '45' | '60' | 'endOfTrack';
export type SidePanelMode = 'closed' | 'queue' | 'lyrics';

interface PlayerTimeContextValue {
  currentTime: number;
  duration: number;
}

interface PlayerContextValue {
  currentTrack: Track | null;
  queue: Track[];
  queueIndex: number;
  isPlaying: boolean;
  isBuffering: boolean;
  repeatMode: RepeatMode;
  shuffle: boolean;
  volume: number;
  muted: boolean;
  playbackRate: number;
  sleepTimerMode: SleepTimerMode;
  sleepRemainingSec: number | null;
  activePalette: SwirlPalette;
  streamInfo: StreamInfo | null;
  nowPlayingOpen: boolean;
  sidePanel: SidePanelMode;
  eqModalOpen: boolean;
  error: string | null;

  playTrack: (track: Track, queueList?: Track[], startIndex?: number) => Promise<void>;
  playQueueAt: (index: number) => Promise<void>;
  togglePlayPause: () => Promise<void>;
  nextTrack: () => Promise<void>;
  prevTrack: () => Promise<void>;
  seek: (seconds: number) => void;
  setVolume: (v: number) => void;
  toggleMute: () => void;
  cycleRepeat: () => void;
  toggleShuffle: () => void;
  setPlaybackRate: (rate: number) => void;
  setSleepTimer: (mode: SleepTimerMode) => void;
  playNextInQueue: (track: Track) => void;
  addToQueue: (track: Track) => void;
  removeFromQueue: (index: number) => void;
  moveQueueItem: (from: number, to: number) => void;
  clearQueue: () => void;
  startRadio: (track: Track) => Promise<void>;
  setNowPlayingOpen: (open: boolean) => void;
  setSidePanel: (mode: SidePanelMode) => void;
  setEqModalOpen: (open: boolean) => void;
  clearError: () => void;
}

const MAX_RETRIES_PER_TRACK = 1;
const MAX_CONSECUTIVE_AUTO_SKIPS = 3;

/** The song that plays next, looked up shortly before the current one ends. */
interface SongAhead {
  index: number;
  videoId: string;
  quality: AudioQuality;
  found: Promise<TrackResolveResponse | null>;
}

/** Stream details and radio of a YouTube song. Playback does not depend on them. */
async function lookUp(
  track: Track,
  quality: AudioQuality,
  withRadio = false
): Promise<TrackResolveResponse | null> {
  if (track.source !== 'youtube' || track.videoId.startsWith('local:')) return null;
  try {
    return await api.resolveTrack(track.videoId, withRadio, quality);
  } catch {
    return null;
  }
}

const PlayerContext = createContext<PlayerContextValue | null>(null);
const PlayerTimeContext = createContext<PlayerTimeContextValue>({ currentTime: 0, duration: 0 });

export const PlayerProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { settings, updateSettings } = useSettings();
  const { isLiked, toggleLike, recordHistory, showToast } = useLibrary();

  const [queue, setQueue] = useState<Track[]>([]);
  const [queueIndex, setQueueIndex] = useState<number>(-1);
  const [isPlaying, setIsPlaying] = useState<boolean>(false);
  const [isBuffering, setIsBuffering] = useState<boolean>(false);
  const [currentTime, setCurrentTime] = useState<number>(0);
  const [duration, setDuration] = useState<number>(0);
  const [repeatMode, setRepeatMode] = useState<RepeatMode>('off');
  const [shuffle, setShuffle] = useState<boolean>(false);
  const [volume, setVolumeState] = useState<number>(0.9);
  const [muted, setMutedState] = useState<boolean>(false);
  const [sleepTimerMode, setSleepTimerMode] = useState<SleepTimerMode>('off');
  const [sleepRemainingSec, setSleepRemainingSec] = useState<number | null>(null);
  const [activePalette, setActivePalette] = useState<SwirlPalette>(DEFAULT_SWIRL_PALETTE);
  const [streamInfo, setStreamInfo] = useState<StreamInfo | null>(null);
  const [nowPlayingOpen, setNowPlayingOpen] = useState<boolean>(false);
  const [sidePanel, setSidePanel] = useState<SidePanelMode>('closed');
  const [eqModalOpen, setEqModalOpen] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const playbackRate = settings.playbackSpeed;
  const currentTrack = queueIndex >= 0 && queueIndex < queue.length ? queue[queueIndex] : null;

  // Refs for audio callbacks avoiding stale closures
  const queueRef = useRef(queue);
  const queueIndexRef = useRef(queueIndex);
  const repeatRef = useRef(repeatMode);
  const shuffleRef = useRef(shuffle);
  const qualityRef = useRef(settings.audioQuality);
  const sleepModeRef = useRef(sleepTimerMode);
  const playbackRateRef = useRef(playbackRate);
  const isPlayingRef = useRef(isPlaying);
  const listenRef = useRef<Listen | null>(null);
  const lastNativePosPushRef = useRef<number>(0);
  const aheadRef = useRef<SongAhead | null>(null);
  const retryCountForCurrentRef = useRef<number>(0);
  const consecutiveAutoSkipsRef = useRef<number>(0);
  const recoveringRef = useRef<boolean>(false);
  const recoveryTimerRef = useRef<number | null>(null);

  queueRef.current = queue;
  queueIndexRef.current = queueIndex;
  repeatRef.current = repeatMode;
  shuffleRef.current = shuffle;
  qualityRef.current = settings.audioQuality;
  sleepModeRef.current = sleepTimerMode;
  playbackRateRef.current = playbackRate;
  isPlayingRef.current = isPlaying;

  useEffect(() => {
    return () => {
      if (recoveryTimerRef.current !== null) {
        window.clearTimeout(recoveryTimerRef.current);
        recoveryTimerRef.current = null;
      }
    };
  }, []);

  // Extract perceptual OKLCH SwirlPalette on track change
  useEffect(() => {
    if (!currentTrack?.thumbnailUrl) {
      setActivePalette(DEFAULT_SWIRL_PALETTE);
      return;
    }
    let cancelled = false;
    const proxied = artworkProxyUrl(currentTrack.thumbnailUrl, 160);
    void extractPaletteFromImageUrl(proxied).then((pal) => {
      if (!cancelled) setActivePalette(pal);
    });
    return () => {
      cancelled = true;
    };
  }, [currentTrack?.videoId, currentTrack?.thumbnailUrl]);

  // Sync MediaSession (web only) + Android Native Bridge metadata
  useEffect(() => {
    if (!currentTrack) return;
    const origin = getAbsoluteOriginForBridge();
    const proxied = artworkProxyUrl(currentTrack.thumbnailUrl, 480);
    const absArtwork =
      proxied && proxied.startsWith('/') ? `${origin}${proxied}` : proxied;

    if (!isAndroidNative() && 'mediaSession' in navigator) {
      try {
        navigator.mediaSession.metadata = new MediaMetadata({
          title: currentTrack.title,
          artist: currentTrack.artist,
          album: currentTrack.album || 'Rinoto',
          artwork: absArtwork
            ? [
                { src: absArtwork, sizes: '480x480', type: 'image/jpeg' },
              ]
            : [],
        });
        navigator.mediaSession.playbackState = isPlaying ? 'playing' : 'paused';
      } catch {
        // ignore unsupported browser fields
      }
    }

    pushNativeMetadata({
      videoId: currentTrack.videoId,
      title: currentTrack.title,
      artist: currentTrack.artist,
      album: currentTrack.album || 'Rinoto',
      artworkUrl: absArtwork,
      durationMs: Math.round((duration || currentTrack.durationMs / 1000) * 1000),
      positionMs: Math.round(currentTime * 1000),
      isPlaying,
      isLiked: isLiked(currentTrack.videoId),
      canSkipPrev: queueIndex > 0 || repeatMode === 'all',
      canSkipNext:
        queueIndex < queue.length - 1 || repeatMode === 'all' || (shuffle && queue.length > 1),
    });
    pushNativePlaybackState(
      isPlaying,
      currentTime * 1000,
      (duration || currentTrack.durationMs / 1000) * 1000,
      playbackRate
    );
  }, [
    currentTrack,
    isPlaying,
    duration,
    queueIndex,
    queue.length,
    repeatMode,
    shuffle,
    playbackRate,
    isLiked,
  ]);

  const computeNextIndex = useCallback((curIdx: number, list: Track[]): number => {
    if (list.length === 0) return -1;
    if (repeatRef.current === 'one') return curIdx;
    if (shuffleRef.current && list.length > 1) {
      let pick = curIdx;
      for (let i = 0; i < 6 && pick === curIdx; i++) {
        pick = Math.floor(Math.random() * list.length);
      }
      return pick;
    }
    if (curIdx + 1 < list.length) return curIdx + 1;
    if (repeatRef.current === 'all') return 0;
    return -1;
  }, []);

  const upcomingIndex = useCallback((): number => {
    const ahead = aheadRef.current;
    // Shuffle draws a new song at every call: keep the one that was looked up.
    if (
      ahead &&
      shuffleRef.current &&
      repeatRef.current !== 'one' &&
      ahead.index !== queueIndexRef.current &&
      queueRef.current[ahead.index]?.videoId === ahead.videoId
    ) {
      return ahead.index;
    }
    return computeNextIndex(queueIndexRef.current, queueRef.current);
  }, [computeNextIndex]);

  const clearRecoveryTimer = useCallback(() => {
    if (recoveryTimerRef.current !== null) {
      window.clearTimeout(recoveryTimerRef.current);
      recoveryTimerRef.current = null;
    }
    recoveringRef.current = false;
  }, []);

  const handlePlaybackRecoveryRef = useRef<(reason: string) => void>(() => undefined);

  const loadTrackByIndex = useCallback(
    async (index: number, list: Track[], fetchRadioIfSolo = false, cacheBust?: number) => {
      const target = list[index];
      if (!target) return;

      setError(null);
      setStreamInfo(null);
      setCurrentTime(0);
      setDuration(target.durationMs ? target.durationMs / 1000 : 0);
      // With `cacheBust` this is the same play, loaded again after an error.
      if (cacheBust === undefined || !listenRef.current) {
        listenRef.current?.save();
        listenRef.current = new Listen(target, recordHistory);
      }
      aheadRef.current = null;
      setNativeTransitioning(true);

      const streamUrl = trackStreamUrl(target, qualityRef.current, cacheBust);
      try {
        await audioEngine.loadAndPlay(streamUrl, true);
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Unable to start audio playback';
        setError(msg);
        handlePlaybackRecoveryRef.current(msg);
      }

      // Resolve stream quality metadata + optional Up Next radio asynchronously for YouTube tracks
      void lookUp(target, qualityRef.current, fetchRadioIfSolo).then((res) => {
        if (!res || queueRef.current[queueIndexRef.current]?.videoId !== target.videoId) return;
        setStreamInfo(res.stream);
        if (fetchRadioIfSolo && res.radio && res.radio.length > 0) {
          setQueue((prev) => {
            if (prev.length > 1) return prev;
            const seen = new Set(prev.map((t) => t.videoId));
            const extras = res.radio.filter((r) => !seen.has(r.videoId));
            return [...prev, ...extras];
          });
        }
      });
    },
    [recordHistory]
  );

  handlePlaybackRecoveryRef.current = (reason: string) => {
    if (recoveringRef.current) return;
    if (!queueRef.current[queueIndexRef.current]) return;
    if (!isPlayingRef.current && !audioEngine.isTransitioning()) return;

    const targetIndex = queueIndexRef.current;
    const targetTrack = queueRef.current[targetIndex];
    if (!targetTrack) return;

    if (retryCountForCurrentRef.current < MAX_RETRIES_PER_TRACK) {
      retryCountForCurrentRef.current += 1;
      recoveringRef.current = true;
      setNativeTransitioning(true);
      recoveryTimerRef.current = window.setTimeout(() => {
        recoveryTimerRef.current = null;
        recoveringRef.current = false;
        if (queueIndexRef.current !== targetIndex) return;
        if (queueRef.current[queueIndexRef.current]?.videoId !== targetTrack.videoId) return;
        void loadTrackByIndex(targetIndex, queueRef.current, false, Date.now());
      }, 600);
      return;
    }

    if (consecutiveAutoSkipsRef.current < MAX_CONSECUTIVE_AUTO_SKIPS) {
      const nextIdx = computeNextIndex(targetIndex, queueRef.current);
      if (nextIdx >= 0 && nextIdx !== targetIndex) {
        consecutiveAutoSkipsRef.current += 1;
        retryCountForCurrentRef.current = 0;
        recoveringRef.current = true;
        setNativeTransitioning(true);
        recoveryTimerRef.current = window.setTimeout(() => {
          recoveryTimerRef.current = null;
          recoveringRef.current = false;
          setQueueIndex(nextIdx);
          queueIndexRef.current = nextIdx;
          void loadTrackByIndex(nextIdx, queueRef.current, false);
        }, 250);
        return;
      }
    }

    setNativeTransitioning(false);
    audioEngine.pause();
    setIsPlaying(false);
    setError(reason);
  };

  const playTrack = useCallback(
    async (track: Track, queueList?: Track[], startIndex?: number) => {
      triggerHaptic('select');
      clearRecoveryTimer();
      retryCountForCurrentRef.current = 0;
      consecutiveAutoSkipsRef.current = 0;

      let nextQueue: Track[];
      let nextIdx: number;
      let fetchRadio = false;

      if (queueList && queueList.length > 0) {
        nextQueue = queueList;
        nextIdx =
          typeof startIndex === 'number' && startIndex >= 0
            ? startIndex
            : Math.max(
                0,
                queueList.findIndex((t) => t.videoId === track.videoId)
              );
      } else {
        nextQueue = [track];
        nextIdx = 0;
        fetchRadio = track.source === 'youtube';
      }

      setQueue(nextQueue);
      setQueueIndex(nextIdx);
      queueRef.current = nextQueue;
      queueIndexRef.current = nextIdx;
      await loadTrackByIndex(nextIdx, nextQueue, fetchRadio);
    },
    [clearRecoveryTimer, loadTrackByIndex]
  );

  const playQueueAt = useCallback(
    async (index: number) => {
      if (index < 0 || index >= queueRef.current.length) return;
      clearRecoveryTimer();
      retryCountForCurrentRef.current = 0;
      consecutiveAutoSkipsRef.current = 0;
      setQueueIndex(index);
      queueIndexRef.current = index;
      await loadTrackByIndex(index, queueRef.current, false);
    },
    [clearRecoveryTimer, loadTrackByIndex]
  );

  const nextTrack = useCallback(async () => {
    triggerHaptic('tick');
    clearRecoveryTimer();
    retryCountForCurrentRef.current = 0;
    consecutiveAutoSkipsRef.current = 0;

    const nextIdx = upcomingIndex();
    if (nextIdx >= 0) {
      setNativeTransitioning(true);
      setQueueIndex(nextIdx);
      queueIndexRef.current = nextIdx;
      await loadTrackByIndex(nextIdx, queueRef.current, false);
    } else {
      setNativeTransitioning(false);
      audioEngine.pause();
      setIsPlaying(false);
      pushNativePlaybackState(false, 0, audioEngine.getDuration() * 1000, playbackRateRef.current);
    }
  }, [clearRecoveryTimer, upcomingIndex, loadTrackByIndex]);

  const prevTrack = useCallback(async () => {
    triggerHaptic('tick');
    clearRecoveryTimer();
    retryCountForCurrentRef.current = 0;
    consecutiveAutoSkipsRef.current = 0;

    if (audioEngine.getCurrentTime() > 3.5) {
      audioEngine.seek(0);
      setCurrentTime(0);
      return;
    }
    const list = queueRef.current;
    if (list.length === 0) return;
    let prevIdx = queueIndexRef.current - 1;
    if (prevIdx < 0) {
      prevIdx = repeatRef.current === 'all' ? list.length - 1 : 0;
    }
    setNativeTransitioning(true);
    setQueueIndex(prevIdx);
    queueIndexRef.current = prevIdx;
    await loadTrackByIndex(prevIdx, list, false);
  }, [clearRecoveryTimer, loadTrackByIndex]);

  const togglePlayPause = useCallback(async () => {
    triggerHaptic('tick');
    if (!queueRef.current[queueIndexRef.current]) return;
    if (audioEngine.isPlaying()) {
      clearRecoveryTimer();
      audioEngine.pause();
    } else {
      try {
        await audioEngine.play();
      } catch {
        // retry reload if element was unloaded
        await loadTrackByIndex(queueIndexRef.current, queueRef.current, false, Date.now());
      }
    }
  }, [clearRecoveryTimer, loadTrackByIndex]);

  const seek = useCallback((seconds: number) => {
    audioEngine.seek(seconds);
    setCurrentTime(seconds);
    pushNativePlaybackState(
      audioEngine.isPlaying(),
      seconds * 1000,
      audioEngine.getDuration() * 1000,
      playbackRateRef.current
    );
  }, []);

  // Wire Dual-Deck Audio Engine callbacks
  useEffect(() => {
    audioEngine.setCallbacks({
      onTimeUpdate: (cur, dur) => {
        setCurrentTime(cur);
        if (dur > 0) setDuration(dur);

        // Once the track actually advances smoothly, reset retry/auto-skip counters
        if (cur >= 1.5 && audioEngine.isPlaying()) {
          retryCountForCurrentRef.current = 0;
          consecutiveAutoSkipsRef.current = 0;
        }

        // Look up the next song ~15s before end, which also warms the Rust stream cache
        if (dur > 25 && dur - cur <= 15 && dur - cur > 2) {
          const index = upcomingIndex();
          const nextT = queueRef.current[index];
          if (nextT && index !== queueIndexRef.current) {
            const { videoId } = nextT;
            const quality = qualityRef.current;
            const ahead = aheadRef.current;
            if (ahead?.index !== index || ahead.videoId !== videoId || ahead.quality !== quality) {
              aheadRef.current = { index, videoId, quality, found: lookUp(nextT, quality) };
            }
          }
        }

        listenRef.current?.tick(cur, audioEngine.isPlaying(), playbackRateRef.current);

        // Throttle native playback position pushes to once per second
        const now = performance.now();
        if (now - lastNativePosPushRef.current > 1000) {
          lastNativePosPushRef.current = now;
          pushNativePlaybackState(audioEngine.isPlaying(), cur * 1000, dur * 1000, playbackRateRef.current);
          if (!isAndroidNative() && 'mediaSession' in navigator && dur > 0 && 'setPositionState' in navigator.mediaSession) {
            try {
              navigator.mediaSession.setPositionState({
                duration: dur,
                playbackRate: playbackRateRef.current,
                position: Math.min(cur, dur),
              });
            } catch {
              // ignore
            }
          }
        }
      },
      onPlayStateChange: (playing) => {
        setIsPlaying(playing);
        if (!playing) listenRef.current?.save();
      },
      onBufferingChange: (buf) => {
        setIsBuffering(buf);
      },
      onTransitioningChange: (transitioning) => {
        setNativeTransitioning(transitioning);
      },
      onStall: (msg) => {
        handlePlaybackRecoveryRef.current(msg);
      },
      onError: (msg) => {
        setError(msg);
        handlePlaybackRecoveryRef.current(msg);
      },
      onEnded: () => {
        listenRef.current?.save();
        if (sleepModeRef.current === 'endOfTrack') {
          clearRecoveryTimer();
          setNativeTransitioning(false);
          setSleepTimerMode('off');
          setSleepRemainingSec(null);
          setIsPlaying(false);
          return;
        }
        const nextIdx = upcomingIndex();
        if (nextIdx >= 0) {
          setNativeTransitioning(true);
        } else {
          setNativeTransitioning(false);
        }
        void nextTrack();
      },
      onCrossfadeRequest: () => {
        if (sleepModeRef.current === 'endOfTrack' || repeatRef.current === 'one') {
          return null;
        }
        const nextIdx = upcomingIndex();
        if (nextIdx < 0 || nextIdx === queueIndexRef.current) return null;
        const nextT = queueRef.current[nextIdx];
        if (!nextT) return null;
        return {
          url: trackStreamUrl(nextT, qualityRef.current),
          commit: () => {
            setQueueIndex(nextIdx);
            queueIndexRef.current = nextIdx;
            listenRef.current?.save();
            listenRef.current = new Listen(nextT, recordHistory);

            const ahead = aheadRef.current;
            aheadRef.current = null;
            setStreamInfo(null);
            const found = ahead?.videoId === nextT.videoId ? ahead.found : Promise.resolve(null);
            void found
              .then((res) => res ?? lookUp(nextT, qualityRef.current))
              .then((res) => {
                if (!res || queueRef.current[queueIndexRef.current]?.videoId !== nextT.videoId) return;
                setStreamInfo(res.stream);
              });
          },
        };
      },
    });
  }, [clearRecoveryTimer, upcomingIndex, nextTrack, recordHistory]);

  // Wire Browser MediaSession action handlers (web only) + Android Native JS Bridge actions (§7.3)
  useEffect(() => {
    if (!isAndroidNative() && 'mediaSession' in navigator) {
      const bind = (action: MediaSessionAction, fn: MediaSessionActionHandler) => {
        try {
          navigator.mediaSession.setActionHandler(action, fn);
        } catch {
          // unsupported action on this browser
        }
      };
      bind('play', () => void togglePlayPause());
      bind('pause', () => {
        clearRecoveryTimer();
        audioEngine.pause();
      });
      bind('nexttrack', () => void nextTrack());
      bind('previoustrack', () => void prevTrack());
      bind('seekto', (details) => {
        if (typeof details.seekTime === 'number') seek(details.seekTime);
      });
      bind('seekbackward', (details) => {
        seek(Math.max(0, audioEngine.getCurrentTime() - (details.seekOffset ?? 10)));
      });
      bind('seekforward', (details) => {
        seek(audioEngine.getCurrentTime() + (details.seekOffset ?? 10));
      });
    }

    const unsubscribe = subscribeNativeMediaActions((action) => {
      switch (action.type) {
        case 'play':
          void audioEngine.play().catch(() => {
            void loadTrackByIndex(queueIndexRef.current, queueRef.current, false, Date.now());
          });
          break;
        case 'pause':
        case 'stop':
          clearRecoveryTimer();
          audioEngine.pause();
          break;
        case 'toggle':
          void togglePlayPause();
          break;
        case 'next':
          void nextTrack();
          break;
        case 'previous':
          void prevTrack();
          break;
        case 'seek':
          seek(action.positionMs / 1000);
          break;
        case 'toggleLike': {
          const active = queueRef.current[queueIndexRef.current];
          if (active) void toggleLike(active);
          break;
        }
      }
    });

    return unsubscribe;
  }, [clearRecoveryTimer, loadTrackByIndex, nextTrack, prevTrack, seek, toggleLike, togglePlayPause]);

  // Sleep timer countdown
  useEffect(() => {
    if (sleepTimerMode === 'off' || sleepTimerMode === 'endOfTrack') {
      setSleepRemainingSec(null);
      return;
    }
    const mins = Number(sleepTimerMode);
    setSleepRemainingSec(mins * 60);
    const id = window.setInterval(() => {
      setSleepRemainingSec((prev) => {
        if (prev === null) return null;
        if (prev <= 1) {
          audioEngine.pause();
          setSleepTimerMode('off');
          return null;
        }
        return prev - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [sleepTimerMode]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (e.code === 'Space') {
        if (queueRef.current.length > 0) {
          e.preventDefault();
          void togglePlayPause();
        }
      } else if (e.key === 'ArrowRight' && e.altKey) {
        e.preventDefault();
        void nextTrack();
      } else if (e.key === 'ArrowLeft' && e.altKey) {
        e.preventDefault();
        void prevTrack();
      } else if (e.key === 'm' || e.key === 'M') {
        setMutedState((prev) => {
          const next = !prev;
          audioEngine.setMuted(next);
          return next;
        });
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [nextTrack, prevTrack, togglePlayPause]);

  const setVolume = useCallback((v: number) => {
    const clamped = Math.max(0, Math.min(1, v));
    setVolumeState(clamped);
    if (clamped > 0) {
      setMutedState(false);
      audioEngine.setMuted(false);
    }
    audioEngine.setVolume(clamped);
  }, []);

  const toggleMute = useCallback(() => {
    setMutedState((prev) => {
      const next = !prev;
      audioEngine.setMuted(next);
      return next;
    });
  }, []);

  const cycleRepeat = useCallback(() => {
    triggerHaptic('tick');
    setRepeatMode((prev) => (prev === 'off' ? 'all' : prev === 'all' ? 'one' : 'off'));
  }, []);

  const toggleShuffle = useCallback(() => {
    triggerHaptic('tick');
    setShuffle((prev) => !prev);
  }, []);

  const setPlaybackRate = useCallback(
    (rate: number) => updateSettings({ playbackSpeed: Math.max(0.5, Math.min(2.0, rate)) }),
    [updateSettings]
  );

  const setSleepTimer = useCallback((mode: SleepTimerMode) => {
    setSleepTimerMode(mode);
  }, []);

  const playNextInQueue = useCallback(
    (track: Track) => {
      setQueue((prev) => {
        if (prev.length === 0) return [track];
        const copy = [...prev];
        const insertAt = Math.min(copy.length, Math.max(0, queueIndexRef.current + 1));
        copy.splice(insertAt, 0, track);
        return copy;
      });
      showToast(`+ ${track.title}`, 'success');
    },
    [showToast]
  );

  const addToQueue = useCallback(
    (track: Track) => {
      setQueue((prev) => [...prev, track]);
      showToast(`+ ${track.title}`, 'success');
    },
    [showToast]
  );

  const removeFromQueue = useCallback((index: number) => {
    setQueue((prev) => {
      if (index < 0 || index >= prev.length) return prev;
      const copy = [...prev];
      copy.splice(index, 1);
      return copy;
    });
    setQueueIndex((prevIdx) => {
      if (index < prevIdx) return prevIdx - 1;
      if (index === prevIdx) return Math.min(prevIdx, Math.max(0, queueRef.current.length - 2));
      return prevIdx;
    });
  }, []);

  const moveQueueItem = useCallback((from: number, to: number) => {
    setQueue((prev) => {
      if (from < 0 || to < 0 || from >= prev.length || to >= prev.length || from === to) return prev;
      const copy = [...prev];
      const [item] = copy.splice(from, 1);
      copy.splice(to, 0, item);
      return copy;
    });
    setQueueIndex((cur) => {
      if (cur === from) return to;
      if (from < cur && to >= cur) return cur - 1;
      if (from > cur && to <= cur) return cur + 1;
      return cur;
    });
  }, []);

  const clearQueue = useCallback(() => {
    const active = queueRef.current[queueIndexRef.current];
    if (active) {
      setQueue([active]);
      setQueueIndex(0);
    } else {
      setQueue([]);
      setQueueIndex(-1);
    }
  }, []);

  const startRadio = useCallback(
    async (track: Track) => {
      await playTrack(track);
    },
    [playTrack]
  );

  const clearError = useCallback(() => setError(null), []);

  const value = useMemo<PlayerContextValue>(
    () => ({
      currentTrack,
      queue,
      queueIndex,
      isPlaying,
      isBuffering,
      repeatMode,
      shuffle,
      volume,
      muted,
      playbackRate,
      sleepTimerMode,
      sleepRemainingSec,
      activePalette,
      streamInfo,
      nowPlayingOpen,
      sidePanel,
      eqModalOpen,
      error,
      playTrack,
      playQueueAt,
      togglePlayPause,
      nextTrack,
      prevTrack,
      seek,
      setVolume,
      toggleMute,
      cycleRepeat,
      toggleShuffle,
      setPlaybackRate,
      setSleepTimer,
      playNextInQueue,
      addToQueue,
      removeFromQueue,
      moveQueueItem,
      clearQueue,
      startRadio,
      setNowPlayingOpen,
      setSidePanel,
      setEqModalOpen,
      clearError,
    }),
    [
      currentTrack,
      queue,
      queueIndex,
      isPlaying,
      isBuffering,
      repeatMode,
      shuffle,
      volume,
      muted,
      playbackRate,
      sleepTimerMode,
      sleepRemainingSec,
      activePalette,
      streamInfo,
      nowPlayingOpen,
      sidePanel,
      eqModalOpen,
      error,
      playTrack,
      playQueueAt,
      togglePlayPause,
      nextTrack,
      prevTrack,
      seek,
      setVolume,
      toggleMute,
      cycleRepeat,
      toggleShuffle,
      setPlaybackRate,
      setSleepTimer,
      playNextInQueue,
      addToQueue,
      removeFromQueue,
      moveQueueItem,
      clearQueue,
      startRadio,
      clearError,
    ]
  );

  const timeValue = useMemo<PlayerTimeContextValue>(
    () => ({ currentTime, duration }),
    [currentTime, duration]
  );

  return (
    <PlayerContext.Provider value={value}>
      <PlayerTimeContext.Provider value={timeValue}>{children}</PlayerTimeContext.Provider>
    </PlayerContext.Provider>
  );
};

export function usePlayer(): PlayerContextValue {
  const ctx = useContext(PlayerContext);
  if (!ctx) throw new Error('usePlayer must be used inside PlayerProvider');
  return ctx;
}

export function usePlayerTime(): PlayerTimeContextValue {
  return useContext(PlayerTimeContext);
}
