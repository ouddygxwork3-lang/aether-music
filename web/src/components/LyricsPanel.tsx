import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Languages,
  Share2,
  SlidersHorizontal,
  RotateCcw,
  Music2,
  Loader2,
  ArrowDownCircle,
} from 'lucide-react';
import { api } from '../api/client';
import type { LyricsResponse } from '../types/api';
import { usePlayer, usePlayerTime } from '../store/PlayerContext';
import { useSettings } from '../store/SettingsContext';
import { LyricCardModal } from './LyricCardModal';

interface LyricsPanelProps {
  immersive?: boolean;
}

export const LyricsPanel: React.FC<LyricsPanelProps> = ({ immersive = false }) => {
  const { currentTrack, seek, activePalette } = usePlayer();
  const { currentTime } = usePlayerTime();
  const { settings, t } = useSettings();

  const [lyrics, setLyrics] = useState<LyricsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [offsetSec, setOffsetSec] = useState(0);
  const [showOffset, setShowOffset] = useState(false);

  const [translateOn, setTranslateOn] = useState(false);
  const [translating, setTranslating] = useState(false);
  const [translatedLines, setTranslatedLines] = useState<string[] | null>(null);
  const [cardOpen, setCardOpen] = useState(false);

  const [userScrolling, setUserScrolling] = useState(false);
  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const lineRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const scrollResumeTimerRef = useRef<number | null>(null);

  // Fetch lyrics on track change
  useEffect(() => {
    if (!currentTrack) {
      setLyrics(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setTranslatedLines(null);
    setTranslateOn(false);
    setOffsetSec(0);

    void api
      .getLyrics({
        title: currentTrack.title,
        artist: currentTrack.artist,
        album: currentTrack.album,
        duration: currentTrack.durationMs ? currentTrack.durationMs / 1000 : undefined,
        videoId: currentTrack.source === 'youtube' ? currentTrack.videoId : undefined,
      })
      .then((res) => {
        if (!cancelled) setLyrics(res);
      })
      .catch(() => {
        if (!cancelled) {
          setLyrics({
            found: false,
            synced: false,
            instrumental: false,
            provider: null,
            lines: [],
            plainLyrics: null,
          });
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [currentTrack?.videoId, currentTrack?.title, currentTrack?.artist]);

  const effectiveTimeMs = (currentTime + offsetSec) * 1000;

  const activeIndex = useMemo(() => {
    if (!lyrics?.synced || !lyrics.lines.length) return -1;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      if (effectiveTimeMs >= lyrics.lines[i].timeMs) {
        idx = i;
      } else {
        break;
      }
    }
    return idx;
  }, [lyrics, effectiveTimeMs]);

  // Smooth auto-scroll active line into view
  useEffect(() => {
    if (userScrolling || activeIndex < 0) return;
    const el = lineRefs.current[activeIndex];
    if (el && scrollContainerRef.current) {
      el.scrollIntoView({
        behavior: settings.reduceMotion ? 'auto' : 'smooth',
        block: 'center',
      });
    }
  }, [activeIndex, userScrolling, settings.reduceMotion]);

  const handleManualScroll = () => {
    setUserScrolling(true);
    if (scrollResumeTimerRef.current) window.clearTimeout(scrollResumeTimerRef.current);
    scrollResumeTimerRef.current = window.setTimeout(() => {
      setUserScrolling(false);
    }, 5500);
  };

  const handleToggleTranslate = async () => {
    if (translateOn) {
      setTranslateOn(false);
      return;
    }
    setTranslateOn(true);
    if (translatedLines || !lyrics) return;

    const sourceTexts =
      lyrics.lines.length > 0
        ? lyrics.lines.map((l) => l.text)
        : (lyrics.plainLyrics || '').split('\n');

    if (sourceTexts.every((s) => !s.trim())) return;

    setTranslating(true);
    try {
      const targetLang = settings.lyricsTranslationLang || settings.language || 'th';
      const res = await api.translateLyrics(sourceTexts, targetLang);
      setTranslatedLines(res.translatedLines);
    } catch {
      setTranslateOn(false);
    } finally {
      setTranslating(false);
    }
  };

  const normalizedLines = useMemo(() => {
    if (!lyrics) return [];
    if (lyrics.lines.length > 0) return lyrics.lines;
    if (lyrics.plainLyrics) {
      return lyrics.plainLyrics.split('\n').map((text, idx) => ({
        timeMs: idx * 3000,
        endTimeMs: null,
        text,
        alignment: 'start' as const,
        isGap: text.trim().length === 0,
      }));
    }
    return [];
  }, [lyrics]);

  if (!currentTrack) {
    return (
      <div className="h-full flex flex-col items-center justify-center text-center p-8 opacity-60">
        <Music2 className="w-10 h-10 mb-3" />
        <p className="text-sm">{t('player.noLyrics')}</p>
      </div>
    );
  }

  return (
    <div className="relative h-full flex flex-col overflow-hidden">
      {/* Controls bar */}
      <div className="shrink-0 flex flex-wrap items-center justify-between gap-2 pb-3 border-b border-white/10">
        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={!lyrics?.found || translating}
            onClick={() => void handleToggleTranslate()}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold transition-all disabled:opacity-40 ${
              translateOn
                ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                : 'bg-white/10 hover:bg-white/18 text-current'
            }`}
          >
            {translating ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <Languages className="w-3.5 h-3.5" />
            )}
            <span>{translating ? t('player.translating') : t('player.translateLyrics')}</span>
          </button>

          {lyrics?.synced && (
            <button
              type="button"
              onClick={() => setShowOffset((v) => !v)}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold transition-all ${
                showOffset || offsetSec !== 0
                  ? 'bg-white/22 text-white'
                  : 'bg-white/10 hover:bg-white/18 text-current'
              }`}
            >
              <SlidersHorizontal className="w-3.5 h-3.5" />
              <span>
                {offsetSec === 0
                  ? t('player.lyricsOffset')
                  : `${offsetSec > 0 ? '+' : ''}${offsetSec.toFixed(1)}s`}
              </span>
            </button>
          )}
        </div>

        {lyrics?.found && normalizedLines.length > 0 && (
          <button
            type="button"
            onClick={() => setCardOpen(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold bg-white/10 hover:bg-white/20 transition-colors"
          >
            <Share2 className="w-3.5 h-3.5" />
            <span>{t('player.shareLyrics')}</span>
          </button>
        )}
      </div>

      {/* Live Timing Offset Slider (-3s to +3s) */}
      {showOffset && lyrics?.synced && (
        <div className="shrink-0 mt-2.5 px-3.5 py-2.5 rounded-[14px] bg-black/25 backdrop-blur-md flex items-center gap-3">
          <span className="text-xs font-semibold opacity-80 shrink-0">
            {t('player.lyricsOffset')}
          </span>
          <input
            type="range"
            min={-3}
            max={3}
            step={0.1}
            value={offsetSec}
            onChange={(e) => setOffsetSec(parseFloat(e.target.value))}
            className="flex-1 aether-slider"
          />
          <span className="text-xs font-mono tabular-nums w-12 text-right">
            {offsetSec > 0 ? `+${offsetSec.toFixed(1)}s` : `${offsetSec.toFixed(1)}s`}
          </span>
          <button
            type="button"
            onClick={() => setOffsetSec(0)}
            title="Reset offset"
            className="p-1.5 rounded-full hover:bg-white/15"
          >
            <RotateCcw className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Lyrics body */}
      <div
        ref={scrollContainerRef}
        onWheel={handleManualScroll}
        onTouchMove={handleManualScroll}
        className="flex-1 overflow-y-auto no-scrollbar py-10 px-2 space-y-5"
        style={{
          maskImage:
            'linear-gradient(to bottom, transparent 0%, black 10%, black 88%, transparent 100%)',
          WebkitMaskImage:
            'linear-gradient(to bottom, transparent 0%, black 10%, black 88%, transparent 100%)',
        }}
      >
        {loading ? (
          <div className="space-y-5 py-8 animate-pulse">
            {[72, 58, 84, 65, 76, 52].map((w, i) => (
              <div
                key={i}
                className="h-7 rounded-full bg-white/15"
                style={{ width: `${w}%` }}
              />
            ))}
          </div>
        ) : !lyrics?.found ? (
          <div className="h-full min-h-[260px] flex flex-col items-center justify-center text-center opacity-70 px-4">
            <Music2 className="w-12 h-12 mb-3 opacity-60" />
            <p className="text-base font-semibold">{t('player.noLyrics')}</p>
          </div>
        ) : lyrics.instrumental ? (
          <div className="h-full min-h-[260px] flex flex-col items-center justify-center text-center opacity-80">
            <span className="text-4xl mb-3">♪</span>
            <p className="text-lg font-bold">{t('player.instrumental')}</p>
          </div>
        ) : (
          normalizedLines.map((line, i) => {
            if (line.isGap || !line.text.trim()) {
              return (
                <div key={i} className="flex items-center gap-2 py-2 opacity-40">
                  <span className="w-2 h-2 rounded-full bg-current" />
                  <span className="w-2 h-2 rounded-full bg-current" />
                  <span className="w-2 h-2 rounded-full bg-current" />
                </div>
              );
            }

            const isSynced = lyrics.synced;
            const isActive = isSynced && i === activeIndex;
            const dist = isSynced && activeIndex >= 0 ? Math.abs(i - activeIndex) : 0;
            const blurPx =
              !isSynced || isActive || settings.reduceMotion
                ? 0
                : Math.min(1.8, 0.35 + dist * 0.25);

            const opacity = !isSynced
              ? 0.92
              : isActive
                ? 1
                : dist === 1
                  ? 0.56
                  : 0.34;

            return (
              <button
                key={i}
                ref={(el) => {
                  lineRefs.current[i] = el;
                }}
                type="button"
                onClick={() => {
                  if (isSynced) {
                    seek(Math.max(0, line.timeMs / 1000 - offsetSec));
                    setUserScrolling(false);
                  }
                }}
                className={`block w-full transition-all duration-300 origin-left ${
                  line.alignment === 'end' ? 'text-right origin-right' : 'text-left'
                } ${isSynced ? 'cursor-pointer hover:opacity-95' : 'cursor-default'}`}
                style={{
                  opacity,
                  transform: isActive ? 'scale(1.035) translateY(-1px)' : 'scale(1)',
                  filter: blurPx > 0 ? `blur(${blurPx}px)` : 'none',
                  textShadow: isActive ? '0 0 28px rgba(255,255,255,0.34)' : 'none',
                }}
              >
                <p
                  className={`font-extrabold leading-tight tracking-[-0.015em] ${
                    immersive ? 'text-2xl sm:text-3xl md:text-[32px]' : 'text-lg sm:text-xl'
                  }`}
                >
                  {line.text}
                </p>
                {translateOn && translatedLines?.[i] && (
                  <p
                    className={`mt-1.5 font-medium leading-snug ${
                      immersive ? 'text-base sm:text-lg' : 'text-sm'
                    }`}
                    style={{ color: immersive ? activePalette.playerTextTint : 'var(--text-secondary)' }}
                  >
                    {translatedLines[i]}
                  </p>
                )}
              </button>
            );
          })
        )}

        {lyrics?.provider && (
          <p className="pt-8 text-[11px] uppercase tracking-widest opacity-40">
            Lyrics via {lyrics.provider}
          </p>
        )}
      </div>

      {/* Floating Re-Sync pill when manually scrolled */}
      {userScrolling && lyrics?.synced && activeIndex >= 0 && (
        <button
          type="button"
          onClick={() => {
            setUserScrolling(false);
            lineRefs.current[activeIndex]?.scrollIntoView({ behavior: 'smooth', block: 'center' });
          }}
          className="absolute bottom-3 left-1/2 -translate-x-1/2 inline-flex items-center gap-1.5 px-4 py-2 rounded-full glass-elevated text-xs font-bold shadow-xl"
        >
          <ArrowDownCircle className="w-3.5 h-3.5 text-[var(--accent)]" />
          <span>{t('player.syncLyrics')}</span>
        </button>
      )}

      <LyricCardModal
        open={cardOpen}
        onClose={() => setCardOpen(false)}
        track={currentTrack}
        lines={normalizedLines}
        translatedLines={translateOn ? translatedLines : null}
        palette={activePalette}
        initialLineIndex={Math.max(0, activeIndex)}
      />
    </div>
  );
};
