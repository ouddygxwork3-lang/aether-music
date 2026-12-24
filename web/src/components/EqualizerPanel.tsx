import React, { useMemo, useRef } from 'react';
import {
  RotateCcw,
  Cpu,
  ShieldCheck,
  Waves,
  Gauge,
  Moon,
  Sliders,
  Sparkles,
} from 'lucide-react';
import {
  CANONICAL_EQ_FREQS,
  EQ_PRESET_MAP,
  eqComputePreampDb,
  eqFrequencyResponse,
  eqPresetBands,
  eqToneToBands,
} from '../lib/wasmDsp';
import { useSettings } from '../store/SettingsContext';
import { usePlayer, type SleepTimerMode } from '../store/PlayerContext';
import { SpectrumVisualizer } from './SpectrumVisualizer';

const FREQ_LABELS = ['32', '64', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
const SPEED_OPTIONS = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const SLEEP_OPTIONS: Array<{ mode: SleepTimerMode; label: string }> = [
  { mode: 'off', label: 'Off' },
  { mode: '15', label: '15m' },
  { mode: '30', label: '30m' },
  { mode: '45', label: '45m' },
  { mode: '60', label: '60m' },
  { mode: 'endOfTrack', label: 'End' },
];

export const EqualizerPanel: React.FC = () => {
  const { settings, updateSettings, limiterEnabled, setLimiterEnabled, wasmReady, t } =
    useSettings();
  const {
    playbackRate,
    setPlaybackRate,
    sleepTimerMode,
    sleepRemainingSec,
    setSleepTimer,
  } = usePlayer();

  const padRef = useRef<HTMLDivElement | null>(null);
  const draggingPadRef = useRef(false);

  const responseDb = useMemo(
    () => eqFrequencyResponse(settings.eqBands, undefined, 48000, 128),
    [settings.eqBands]
  );

  const preampDb = useMemo(
    () => (settings.eqEnabled ? eqComputePreampDb(settings.eqBands) : 0),
    [settings.eqEnabled, settings.eqBands]
  );

  // Build smooth SVG curve path from SVF magnitude response (-14dB..+14dB)
  const { linePath, fillPath } = useMemo(() => {
    const W = 600;
    const H = 150;
    const midY = H / 2;
    const scaleY = (H * 0.43) / 12;
    const pts: Array<[number, number]> = [];
    for (let i = 0; i < responseDb.length; i++) {
      const x = (i / (responseDb.length - 1)) * W;
      const db = settings.eqEnabled ? Math.max(-13.5, Math.min(13.5, responseDb[i])) : 0;
      const y = midY - db * scaleY;
      pts.push([x, y]);
    }
    const d = pts
      .map(([x, y], i) => `${i === 0 ? 'M' : 'L'} ${x.toFixed(1)} ${y.toFixed(1)}`)
      .join(' ');
    const area = `${d} L ${W} ${midY} L 0 ${midY} Z`;
    return { linePath: d, fillPath: area };
  }, [responseDb, settings.eqEnabled]);

  const handleBandChange = (idx: number, val: number) => {
    const next = [...settings.eqBands];
    next[idx] = Math.round(val * 10) / 10;
    updateSettings({ eqEnabled: true, eqMode: 'manual', eqPreset: 'custom', eqBands: next });
  };

  const handlePresetSelect = (presetKey: string) => {
    const bands = eqPresetBands(presetKey);
    updateSettings(
      {
        eqEnabled: presetKey !== 'flat' ? true : settings.eqEnabled,
        eqMode: 'manual',
        eqPreset: presetKey,
        eqBands: bands,
      },
      true
    );
  };

  const updateToneFromPointer = (clientX: number, clientY: number) => {
    const el = padRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const nx = Math.max(-1, Math.min(1, ((clientX - rect.left) / rect.width) * 2 - 1));
    const ny = Math.max(-1, Math.min(1, 1 - ((clientY - rect.top) / rect.height) * 2));
    const x = Math.round(nx * 5);
    const y = Math.round(ny * 5);
    const bands = eqToneToBands(x, y, settings.eqFocused);
    updateSettings({
      eqEnabled: true,
      eqMode: 'tone',
      eqPreset: 'tone',
      eqToneX: x,
      eqToneY: y,
      eqBands: bands,
    });
  };

  const handleReset = () => {
    updateSettings(
      {
        eqPreset: 'flat',
        eqBands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        eqToneX: 0,
        eqToneY: 0,
        eqBalance: 0,
      },
      true
    );
  };

  return (
    <div className="space-y-6">
      {/* Header Row: Enable toggle + DSP Engine badge + Reset */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => updateSettings({ eqEnabled: !settings.eqEnabled }, true)}
            className={`relative w-12 h-7 rounded-full transition-colors ${
              settings.eqEnabled ? 'bg-[var(--accent)]' : 'bg-[var(--bg-surface-3)]'
            }`}
            aria-label={t('eq.enabled')}
          >
            <span
              className={`absolute top-0.5 left-0.5 w-6 h-6 rounded-full bg-white shadow transition-transform ${
                settings.eqEnabled ? 'translate-x-5' : 'translate-x-0'
              }`}
            />
          </button>
          <div>
            <p className="font-bold text-sm">{t('eq.enabled')}</p>
            <p className="text-xs text-[var(--text-secondary)] flex items-center gap-1.5">
              <Cpu className="w-3.5 h-3.5 text-[var(--accent)]" />
              <span>{wasmReady ? t('eq.wasmActive') : t('eq.jsFallback')}</span>
              <span>·</span>
              <span>
                {t('eq.preamp')}: {preampDb.toFixed(1)} dB
              </span>
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <div className="inline-flex p-1 rounded-full bg-[var(--bg-surface-2)] border border-[var(--border-subtle)]">
            <button
              type="button"
              onClick={() => updateSettings({ eqMode: 'manual' }, true)}
              className={`px-3 py-1 rounded-full text-xs font-semibold transition-all ${
                settings.eqMode === 'manual'
                  ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                  : 'text-[var(--text-secondary)]'
              }`}
            >
              {t('eq.mode.manual')}
            </button>
            <button
              type="button"
              onClick={() => updateSettings({ eqMode: 'tone' }, true)}
              className={`px-3 py-1 rounded-full text-xs font-semibold transition-all ${
                settings.eqMode === 'tone'
                  ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow'
                  : 'text-[var(--text-secondary)]'
              }`}
            >
              {t('eq.mode.tone')}
            </button>
          </div>

          <button
            type="button"
            onClick={handleReset}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-xs font-semibold bg-[var(--bg-surface-2)] hover:bg-[var(--bg-surface-3)] transition-colors"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            <span>{t('eq.reset')}</span>
          </button>
        </div>
      </div>

      {/* Live 60fps FFT Spectrum + SVF Frequency Response Overlay */}
      <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-4 space-y-3">
        <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
          <span className="font-semibold uppercase tracking-wider flex items-center gap-1.5">
            <Sparkles className="w-3.5 h-3.5 text-[var(--accent)]" />
            {t('eq.spectrum')} & SVF Curve
          </span>
          <span className="font-mono">20 Hz — 20 kHz · ±12 dB</span>
        </div>

        <div className="relative h-[156px] rounded-[16px] overflow-hidden bg-black/35 border border-white/5">
          {/* Live FFT Bars behind response curve */}
          <div className="absolute inset-0 px-2 pt-4 pb-1 opacity-75">
            <SpectrumVisualizer bars={48} height={138} />
          </div>

          {/* Exact Cytomic SVF Magnitude Response SVG */}
          <svg
            viewBox="0 0 600 150"
            preserveAspectRatio="none"
            className="absolute inset-0 w-full h-full pointer-events-none"
          >
            <defs>
              <linearGradient id="eqCurveFill" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.32" />
                <stop offset="100%" stopColor="var(--accent)" stopOpacity="0.02" />
              </linearGradient>
            </defs>
            {/* +6 / 0 / -6 dB reference lines */}
            <line x1="0" y1="75" x2="600" y2="75" stroke="rgba(255,255,255,0.18)" strokeDasharray="4 4" />
            <line x1="0" y1="42" x2="600" y2="42" stroke="rgba(255,255,255,0.07)" />
            <line x1="0" y1="108" x2="600" y2="108" stroke="rgba(255,255,255,0.07)" />

            <path d={fillPath} fill="url(#eqCurveFill)" />
            <path
              d={linePath}
              fill="none"
              stroke="var(--accent)"
              strokeWidth="2.8"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </div>
      </div>

      {/* 10-Band Manual Sliders OR Dynamic Tone Pad */}
      {settings.eqMode === 'manual' ? (
        <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-4 sm:p-5">
          <div className="grid grid-cols-5 sm:grid-cols-10 gap-2.5 sm:gap-2">
            {Array.from(CANONICAL_EQ_FREQS).map((freq, idx) => {
              const val = settings.eqBands[idx] ?? 0;
              return (
                <div
                  key={freq}
                  className="flex flex-col items-center gap-2 py-2 rounded-[14px] bg-[var(--bg-surface-2)]/55"
                >
                  <span
                    className={`text-[11px] font-mono font-bold tabular-nums ${
                      val !== 0 && settings.eqEnabled
                        ? 'text-[var(--accent)]'
                        : 'text-[var(--text-muted)]'
                    }`}
                  >
                    {val > 0 ? `+${val.toFixed(1)}` : val.toFixed(1)}
                  </span>

                  <div className="h-32 flex items-center justify-center">
                    <input
                      type="range"
                      min={-12}
                      max={12}
                      step={0.5}
                      value={val}
                      onChange={(e) => handleBandChange(idx, parseFloat(e.target.value))}
                      aria-label={`${FREQ_LABELS[idx]} Hz`}
                      className="aether-slider w-28 -rotate-90"
                    />
                  </div>

                  <span className="text-[11px] font-bold text-[var(--text-secondary)]">
                    {FREQ_LABELS[idx]}
                  </span>
                </div>
              );
            })}
          </div>
        </div>
      ) : (
        <div className="rounded-[22px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-5 space-y-4">
          <div
            ref={padRef}
            onPointerDown={(e) => {
              draggingPadRef.current = true;
              (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
              updateToneFromPointer(e.clientX, e.clientY);
            }}
            onPointerMove={(e) => {
              if (draggingPadRef.current) updateToneFromPointer(e.clientX, e.clientY);
            }}
            onPointerUp={() => {
              draggingPadRef.current = false;
            }}
            className="relative h-56 rounded-[20px] bg-gradient-to-br from-[var(--accent-soft)] via-[var(--bg-surface-2)] to-[var(--bg-surface-3)] border border-[var(--border-subtle)] cursor-crosshair select-none touch-none overflow-hidden"
          >
            {/* Axis lines */}
            <div className="absolute left-1/2 top-0 bottom-0 w-px bg-white/15" />
            <div className="absolute top-1/2 left-0 right-0 h-px bg-white/15" />
            <span className="absolute left-3 top-1/2 -translate-y-1/2 text-xs font-bold opacity-60">
              {t('eq.warm')}
            </span>
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-xs font-bold opacity-60">
              {t('eq.bright')}
            </span>
            <span className="absolute top-2.5 left-1/2 -translate-x-1/2 text-xs font-bold opacity-60">
              {t('eq.forward')}
            </span>
            <span className="absolute bottom-2.5 left-1/2 -translate-x-1/2 text-xs font-bold opacity-60">
              {t('eq.scooped')}
            </span>

            {/* Draggable orb */}
            <div
              className="absolute w-9 h-9 -ml-4.5 -mt-4.5 rounded-full bg-[var(--accent)] shadow-[0_0_24px_var(--accent)] border-2 border-white flex items-center justify-center transition-transform"
              style={{
                left: `${((settings.eqToneX + 5) / 10) * 100}%`,
                top: `${((5 - settings.eqToneY) / 10) * 100}%`,
              }}
            >
              <span className="w-2.5 h-2.5 rounded-full bg-white" />
            </div>
          </div>

          <div className="flex items-center justify-between">
            <span className="text-sm font-semibold">{t('eq.focused')}</span>
            <button
              type="button"
              onClick={() => {
                const nextFocused = !settings.eqFocused;
                const bands = eqToneToBands(settings.eqToneX, settings.eqToneY, nextFocused);
                updateSettings({ eqFocused: nextFocused, eqBands: bands }, true);
              }}
              className={`relative w-11 h-6 rounded-full transition-colors ${
                settings.eqFocused ? 'bg-[var(--accent)]' : 'bg-[var(--bg-surface-3)]'
              }`}
            >
              <span
                className={`absolute top-0.5 left-0.5 w-5 h-5 rounded-full bg-white transition-transform ${
                  settings.eqFocused ? 'translate-x-5' : ''
                }`}
              />
            </button>
          </div>
        </div>
      )}

      {/* Presets (17 audiophile presets) */}
      <div className="space-y-2.5">
        <p className="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)] flex items-center gap-1.5">
          <Sliders className="w-3.5 h-3.5" />
          {t('eq.preset')}
        </p>
        <div className="flex flex-wrap gap-2">
          {Object.entries(EQ_PRESET_MAP).map(([key, item]) => {
            const active = settings.eqPreset === key;
            return (
              <button
                key={key}
                type="button"
                onClick={() => handlePresetSelect(key)}
                className={`px-3.5 py-1.5 rounded-full text-xs font-semibold transition-all press-card ${
                  active
                    ? 'bg-[var(--accent)] text-[var(--on-accent)] shadow-md'
                    : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {settings.language === 'th' ? item.labelTh : item.labelEn}
              </button>
            );
          })}
        </div>
      </div>

      {/* Stereo Balance + Limiter + Automix Crossfade + Speed + Sleep Timer */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {/* Stereo Balance & Limiter */}
        <div className="rounded-[20px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-4 space-y-4">
          <div className="space-y-2">
            <div className="flex items-center justify-between text-xs font-semibold">
              <span>{t('eq.balance')}</span>
              <span className="font-mono text-[var(--text-secondary)]">
                {settings.eqBalance === 0
                  ? 'Center'
                  : settings.eqBalance < 0
                    ? `L ${Math.round(Math.abs(settings.eqBalance) * 100)}%`
                    : `R ${Math.round(settings.eqBalance * 100)}%`}
              </span>
            </div>
            <input
              type="range"
              min={-1}
              max={1}
              step={0.05}
              value={settings.eqBalance}
              onChange={(e) => updateSettings({ eqBalance: parseFloat(e.target.value) })}
              className="w-full aether-slider"
            />
          </div>

          <div className="flex items-center justify-between pt-2 border-t border-[var(--border-subtle)]">
            <span className="text-xs font-semibold flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-[#30D158]" />
              {t('eq.limiter')}
            </span>
            <button
              type="button"
              onClick={() => setLimiterEnabled(!limiterEnabled)}
              className={`relative w-11 h-6 rounded-full transition-colors ${
                limiterEnabled ? 'bg-[#30D158]' : 'bg-[var(--bg-surface-3)]'
              }`}
            >
              <span
                className={`absolute top-0.5 left-0.5 w-5 h-5 rounded-full bg-white transition-transform ${
                  limiterEnabled ? 'translate-x-5' : ''
                }`}
              />
            </button>
          </div>
        </div>

        {/* Crossfade Automix, Playback Speed & Sleep Timer */}
        <div className="rounded-[20px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-4 space-y-4">
          <div className="space-y-2">
            <div className="flex items-center justify-between text-xs font-semibold">
              <span className="flex items-center gap-1.5">
                <Waves className="w-4 h-4 text-[var(--accent)]" />
                {t('player.automixActive')}
              </span>
              <span className="font-mono text-[var(--accent)]">
                {settings.crossfadeSeconds === 0
                  ? t('player.sleepOff')
                  : `${settings.crossfadeSeconds}${t('common.seconds')}`}
              </span>
            </div>
            <input
              type="range"
              min={0}
              max={12}
              step={1}
              value={settings.crossfadeSeconds}
              onChange={(e) =>
                updateSettings({ crossfadeSeconds: parseInt(e.target.value, 10) })
              }
              className="w-full aether-slider"
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <span className="text-xs font-semibold flex items-center gap-1.5">
              <Gauge className="w-4 h-4 text-[var(--text-secondary)]" />
              {t('player.speed')}
            </span>
            <div className="flex gap-1">
              {SPEED_OPTIONS.map((sp) => (
                <button
                  key={sp}
                  type="button"
                  onClick={() => setPlaybackRate(sp)}
                  className={`px-2 py-1 rounded-full text-[11px] font-bold transition-colors ${
                    playbackRate === sp
                      ? 'bg-[var(--accent)] text-[var(--on-accent)]'
                      : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'
                  }`}
                >
                  {sp}x
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <span className="text-xs font-semibold flex items-center gap-1.5">
              <Moon className="w-4 h-4 text-[var(--text-secondary)]" />
              {t('player.sleepTimer')}
              {sleepRemainingSec !== null && (
                <span className="text-[11px] font-mono text-[var(--accent)]">
                  ({Math.floor(sleepRemainingSec / 60)}:
                  {String(sleepRemainingSec % 60).padStart(2, '0')})
                </span>
              )}
            </span>
            <div className="flex gap-1">
              {SLEEP_OPTIONS.map((opt) => (
                <button
                  key={opt.mode}
                  type="button"
                  onClick={() => setSleepTimer(opt.mode)}
                  className={`px-2 py-1 rounded-full text-[11px] font-bold transition-colors ${
                    sleepTimerMode === opt.mode
                      ? 'bg-[var(--accent)] text-[var(--on-accent)]'
                      : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'
                  }`}
                >
                  {opt.mode === 'off'
                    ? t('player.sleepOff')
                    : opt.mode === 'endOfTrack'
                      ? t('player.sleepEndOfTrack')
                      : opt.label}
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
