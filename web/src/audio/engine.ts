import { subscribeAppVisibility } from '../bridge/android';
import {
  CANONICAL_EQ_DEFAULT_QS,
  CANONICAL_EQ_FREQS,
  computeWasmBandEnergies,
  computeWasmSpectrumBars,
  eqComputePreampDb,
  initWasmDsp,
} from '../lib/wasmDsp';

export interface CrossfadeTarget {
  url: string;
  commit: () => void;
}

export interface AudioEngineCallbacks {
  onTimeUpdate: (currentTimeSec: number, durationSec: number) => void;
  onEnded: () => void;
  onPlayStateChange: (playing: boolean) => void;
  onBufferingChange: (buffering: boolean) => void;
  onTransitioningChange: (transitioning: boolean) => void;
  onStall: (message: string) => void;
  onError: (message: string) => void;
  onCrossfadeRequest: () => CrossfadeTarget | null; // returns next track stream URL + commit callback
}

export interface EqConfig {
  enabled: boolean;
  bands: number[];
  balance: number;
  limiterEnabled: boolean;
}

const STALL_TIMEOUT_MS = 12_000;
const CURVE_SAMPLES = 64;

class DualDeckAudioEngine {
  private ctx: AudioContext | null = null;
  private decks: [HTMLAudioElement, HTMLAudioElement];
  private deckSources: [MediaElementAudioSourceNode | null, MediaElementAudioSourceNode | null] = [null, null];
  private deckGains: [GainNode | null, GainNode | null] = [null, null];
  private activeDeck: 0 | 1 = 0;

  private preampNode: GainNode | null = null;
  private eqNodes: BiquadFilterNode[] = [];
  private pannerNode: StereoPannerNode | null = null;
  private limiterNode: DynamicsCompressorNode | null = null;
  private analyserNode: AnalyserNode | null = null;
  private masterGainNode: GainNode | null = null;

  // Sub-audible keepalive oscillator (-120 dBFS) keeps Chromium's WebAudio output
  // track open across background track-transition gaps without affecting audio.
  private keepaliveOsc: OscillatorNode | null = null;
  private keepaliveGain: GainNode | null = null;
  private keepaliveActive = false;

  private timeDomainBuf = new Float32Array(1024);
  private freqByteBuf = new Uint8Array(512);

  private callbacks: Partial<AudioEngineCallbacks> = {};
  private volume = 0.9;
  private muted = false;
  private playbackRate = 1.0;
  private crossfadeSeconds = 0;
  private crossfading = false;
  private crossfadeTimer: number | null = null;
  private crossfadeFallbackTimer: number | null = null;
  private transitioning = false;
  private loadGeneration = 0;
  private stallTimer: number | null = null;
  private lastProgressTime = 0;
  private lastProgressAt = 0;

  private eqConfig: EqConfig = {
    enabled: false,
    bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    balance: 0,
    limiterEnabled: true,
  };
  private graphReady = false;

  constructor() {
    this.decks = [this.createAudioElement(0), this.createAudioElement(1)];
    void initWasmDsp();
    subscribeAppVisibility((visible) => {
      if (visible && this.ctx && this.ctx.state !== 'running' && !this.decks[this.activeDeck].paused) {
        void this.ctx.resume().catch(() => undefined);
      }
    });
  }

  private setTransitioning(next: boolean) {
    if (this.transitioning === next) return;
    this.transitioning = next;
    this.callbacks.onTransitioningChange?.(next);
  }

  private startKeepalive() {
    if (!this.ctx || !this.graphReady || this.keepaliveActive) return;
    try {
      const osc = this.ctx.createOscillator();
      const gain = this.ctx.createGain();
      osc.type = 'sine';
      osc.frequency.value = 20;
      gain.gain.value = 1e-6;
      osc.connect(gain);
      gain.connect(this.ctx.destination);
      osc.start();
      this.keepaliveOsc = osc;
      this.keepaliveGain = gain;
      this.keepaliveActive = true;
    } catch {
      this.keepaliveOsc = null;
      this.keepaliveGain = null;
      this.keepaliveActive = false;
    }
  }

  private stopKeepalive() {
    if (!this.keepaliveActive) return;
    this.keepaliveActive = false;
    try {
      this.keepaliveOsc?.stop();
    } catch {
      // ignore if already stopped
    }
    try {
      this.keepaliveOsc?.disconnect();
    } catch {
      // ignore
    }
    try {
      this.keepaliveGain?.disconnect();
    } catch {
      // ignore
    }
    this.keepaliveOsc = null;
    this.keepaliveGain = null;
  }

  private async resumeContextNonBlocking(maxWaitMs = 250): Promise<void> {
    if (!this.ctx || this.ctx.state === 'running') return;
    let timerId: number | null = null;
    try {
      await Promise.race([
        this.ctx.resume().catch(() => undefined),
        new Promise<void>((resolve) => {
          timerId = window.setTimeout(resolve, maxWaitMs);
        }),
      ]);
    } finally {
      if (timerId !== null) {
        window.clearTimeout(timerId);
      }
    }
  }

  private clearStallTimer() {
    if (this.stallTimer !== null) {
      window.clearTimeout(this.stallTimer);
      this.stallTimer = null;
    }
  }

  private armStallWatchdog(gen: number, checkInitialStart = false) {
    this.clearStallTimer();
    this.stallTimer = window.setTimeout(() => {
      this.stallTimer = null;
      if (gen !== this.loadGeneration) return;
      const el = this.decks[this.activeDeck];
      if (!this.transitioning && el.paused) return;

      const now = performance.now();
      const stuckAtStart =
        checkInitialStart && (el.paused || el.readyState < 3 || el.currentTime <= 0.1);
      const stuckMidStream =
        !checkInitialStart && !el.paused && !el.ended && now - this.lastProgressAt >= STALL_TIMEOUT_MS - 500;

      if (stuckAtStart || stuckMidStream) {
        this.callbacks.onStall?.('Playback stalled during streaming');
      }
    }, STALL_TIMEOUT_MS);
  }

  private createAudioElement(index: 0 | 1): HTMLAudioElement {
    const el = new Audio();
    el.crossOrigin = 'anonymous';
    el.preload = 'auto';
    el.volume = this.volume;

    el.addEventListener('timeupdate', () => {
      if (index !== this.activeDeck) return;
      const cur = Number.isFinite(el.currentTime) ? el.currentTime : 0;
      const dur = Number.isFinite(el.duration) ? el.duration : 0;

      if (!el.paused && cur !== this.lastProgressTime) {
        this.lastProgressTime = cur;
        this.lastProgressAt = performance.now();
        if (this.stallTimer !== null && cur > 0.1) {
          this.clearStallTimer();
        }
        if (this.ctx && this.ctx.state !== 'running') {
          void this.ctx.resume().catch(() => undefined);
        }
      }

      this.callbacks.onTimeUpdate?.(cur, dur);

      // Automix Crossfade trigger
      if (
        this.crossfadeSeconds > 0 &&
        !this.crossfading &&
        !this.transitioning &&
        !el.paused &&
        dur > this.crossfadeSeconds + 4 &&
        dur - cur <= this.crossfadeSeconds
      ) {
        const target = this.callbacks.onCrossfadeRequest?.();
        if (target) {
          void this.performCrossfade(target, this.crossfadeSeconds);
        }
      }
    });

    el.addEventListener('ended', () => {
      if (index !== this.activeDeck) return;
      if (this.crossfading) return;
      this.clearStallTimer();
      // Keep the silent WebAudio bridge open during onEnded so immediate next-track
      // handover keeps Chromium's audio sink alive.
      this.callbacks.onEnded?.();
    });

    el.addEventListener('play', () => {
      if (index === this.activeDeck) {
        this.callbacks.onPlayStateChange?.(true);
      }
    });

    el.addEventListener('pause', () => {
      if (index !== this.activeDeck || this.crossfading || this.transitioning || el.ended) {
        return;
      }
      this.stopKeepalive();
      this.clearStallTimer();
      this.callbacks.onPlayStateChange?.(false);
    });

    el.addEventListener('waiting', () => {
      if (index !== this.activeDeck) return;
      this.callbacks.onBufferingChange?.(true);
      if (!el.paused && this.stallTimer === null) {
        this.armStallWatchdog(this.loadGeneration, false);
      }
    });

    el.addEventListener('stalled', () => {
      if (index !== this.activeDeck) return;
      if (!el.paused && this.stallTimer === null) {
        this.armStallWatchdog(this.loadGeneration, false);
      }
    });

    el.addEventListener('playing', () => {
      if (index !== this.activeDeck) return;
      this.callbacks.onBufferingChange?.(false);
      this.setTransitioning(false);
      this.lastProgressAt = performance.now();
      this.lastProgressTime = Number.isFinite(el.currentTime) ? el.currentTime : 0;
      this.clearStallTimer();
      if (this.ctx && this.ctx.state !== 'running') {
        void this.ctx.resume().catch(() => undefined);
      }
    });

    el.addEventListener('canplay', () => {
      if (index === this.activeDeck) {
        this.callbacks.onBufferingChange?.(false);
      }
    });

    el.addEventListener('error', () => {
      if (index !== this.activeDeck) return;
      this.clearStallTimer();
      this.callbacks.onBufferingChange?.(false);
      const code = el.error?.code;
      const msg =
        code === 2
          ? 'Network error while streaming audio'
          : code === 3
            ? 'Audio decode error'
            : code === 4
              ? 'Audio stream format unavailable'
              : 'Playback error';
      this.callbacks.onError?.(msg);
    });

    return el;
  }

  public setCallbacks(cb: Partial<AudioEngineCallbacks>) {
    this.callbacks = { ...this.callbacks, ...cb };
  }

  private ensureAudioGraph() {
    if (this.graphReady) {
      if (this.ctx && this.ctx.state !== 'running') {
        void this.ctx.resume().catch(() => undefined);
      }
      return;
    }

    try {
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return;

      const ctx = new AudioCtx();
      this.ctx = ctx;

      ctx.onstatechange = () => {
        if (
          ctx.state !== 'running' &&
          (this.isPlaying() || this.transitioning || this.crossfading)
        ) {
          void ctx.resume().catch(() => undefined);
        }
      };

      const preamp = ctx.createGain();
      const panner = typeof ctx.createStereoPanner === 'function' ? ctx.createStereoPanner() : null;
      const limiter = ctx.createDynamicsCompressor();
      limiter.threshold.value = -0.5;
      limiter.knee.value = 2;
      limiter.ratio.value = 18;
      limiter.attack.value = 0.001;
      limiter.release.value = 0.1;

      const analyser = ctx.createAnalyser();
      analyser.fftSize = 1024;
      analyser.smoothingTimeConstant = 0.72;
      this.timeDomainBuf = new Float32Array(analyser.fftSize);
      this.freqByteBuf = new Uint8Array(analyser.frequencyBinCount);

      const masterGain = ctx.createGain();
      masterGain.gain.value = this.muted ? 0 : this.volume;

      // 10-band EQ matching §5.1 exact center frequencies & filter types
      const filters: BiquadFilterNode[] = [];
      for (let i = 0; i < 10; i++) {
        const filter = ctx.createBiquadFilter();
        filter.type = i === 0 ? 'lowshelf' : i === 9 ? 'highshelf' : 'peaking';
        filter.frequency.value = CANONICAL_EQ_FREQS[i];
        filter.Q.value = CANONICAL_EQ_DEFAULT_QS[i];
        filter.gain.value = 0;
        filters.push(filter);
      }

      // Wire chain: preamp -> EQ[0..9] -> panner -> limiter -> analyser -> masterGain -> destination
      let prev: AudioNode = preamp;
      for (const f of filters) {
        prev.connect(f);
        prev = f;
      }
      if (panner) {
        prev.connect(panner);
        prev = panner;
      }
      prev.connect(limiter);
      limiter.connect(analyser);
      analyser.connect(masterGain);
      masterGain.connect(ctx.destination);

      for (const idx of [0, 1] as const) {
        const src = ctx.createMediaElementSource(this.decks[idx]);
        const g = ctx.createGain();
        g.gain.value = idx === this.activeDeck ? 1 : 0;
        src.connect(g);
        g.connect(preamp);
        this.deckSources[idx] = src;
        this.deckGains[idx] = g;
        // Let masterGain control volume so MediaElement stays at 1.0
        this.decks[idx].volume = 1;
      }

      this.preampNode = preamp;
      this.eqNodes = filters;
      this.pannerNode = panner;
      this.limiterNode = limiter;
      this.analyserNode = analyser;
      this.masterGainNode = masterGain;
      this.graphReady = true;

      this.applyEqConfig();
    } catch {
      // Graceful fallback: plain HTMLAudioElement playback without Web Audio graph
      this.graphReady = false;
    }
  }

  public async loadAndPlay(url: string, autoPlay = true): Promise<void> {
    const gen = ++this.loadGeneration;
    this.cancelCrossfade();
    this.clearStallTimer();
    this.ensureAudioGraph();
    this.setTransitioning(autoPlay);
    if (autoPlay) {
      this.startKeepalive();
    }

    // Switch to the alternate deck BEFORE pausing the old deck so Chromium's
    // outgoing pause event never propagates as a user pause.
    const prevIdx = this.activeDeck;
    const nextIdx: 0 | 1 = prevIdx === 0 ? 1 : 0;
    this.activeDeck = nextIdx;

    const prevDeck = this.decks[prevIdx];
    const deck = this.decks[nextIdx];
    prevDeck.pause();
    prevDeck.removeAttribute('src');
    prevDeck.load();

    if (this.graphReady && this.deckGains[0] && this.deckGains[1] && this.ctx) {
      const now = this.ctx.currentTime;
      this.deckGains[nextIdx]!.gain.cancelScheduledValues(now);
      this.deckGains[prevIdx]!.gain.cancelScheduledValues(now);
      this.deckGains[nextIdx]!.gain.setValueAtTime(1, now);
      this.deckGains[prevIdx]!.gain.setValueAtTime(0, now);
    } else {
      const effective = this.muted ? 0 : this.volume;
      deck.volume = effective;
      prevDeck.volume = 0;
    }

    this.lastProgressTime = 0;
    this.lastProgressAt = performance.now();
    this.callbacks.onBufferingChange?.(true);
    deck.src = url;
    deck.playbackRate = this.playbackRate;
    deck.load();

    if (autoPlay) {
      await this.resumeContextNonBlocking(250);
      if (gen !== this.loadGeneration) return;

      this.armStallWatchdog(gen, true);
      try {
        await deck.play();
        if (gen !== this.loadGeneration) return;
        if (this.ctx && this.ctx.state !== 'running') {
          void this.ctx.resume().catch(() => undefined);
        }
      } catch (err) {
        if (gen !== this.loadGeneration) return;
        this.clearStallTimer();
        this.callbacks.onBufferingChange?.(false);
        throw err;
      }
    }
  }

  private async performCrossfade(target: CrossfadeTarget, durationSec: number): Promise<void> {
    const gen = ++this.loadGeneration;
    this.crossfading = true;
    this.setTransitioning(true);
    this.ensureAudioGraph();
    this.startKeepalive();

    const fromIdx = this.activeDeck;
    const toIdx: 0 | 1 = fromIdx === 0 ? 1 : 0;
    const fromDeck = this.decks[fromIdx];
    const toDeck = this.decks[toIdx];

    if (this.graphReady && this.deckGains[fromIdx] && this.deckGains[toIdx] && this.ctx) {
      const ct = this.ctx.currentTime;
      this.deckGains[toIdx]!.gain.cancelScheduledValues(ct);
      this.deckGains[toIdx]!.gain.setValueAtTime(0, ct);
    } else {
      toDeck.volume = 0;
    }

    toDeck.src = target.url;
    toDeck.playbackRate = this.playbackRate;
    toDeck.load();

    try {
      await this.resumeContextNonBlocking(250);
      if (gen !== this.loadGeneration) {
        this.crossfading = false;
        return;
      }
      await toDeck.play();
    } catch {
      if (gen === this.loadGeneration) {
        toDeck.pause();
        toDeck.removeAttribute('src');
        toDeck.load();
        if (this.graphReady && this.deckGains[fromIdx] && this.deckGains[toIdx] && this.ctx) {
          const ct = this.ctx.currentTime;
          this.deckGains[fromIdx]!.gain.cancelScheduledValues(ct);
          this.deckGains[toIdx]!.gain.cancelScheduledValues(ct);
          this.deckGains[fromIdx]!.gain.setValueAtTime(1, ct);
          this.deckGains[toIdx]!.gain.setValueAtTime(0, ct);
        } else {
          const effective = this.muted ? 0 : this.volume;
          fromDeck.volume = effective;
          toDeck.volume = 0;
        }
        this.activeDeck = fromIdx;
        this.crossfading = false;
        this.setTransitioning(false);
      }
      return;
    }

    if (gen !== this.loadGeneration) {
      toDeck.pause();
      toDeck.removeAttribute('src');
      toDeck.load();
      return;
    }

    // Commit UI queue index only after incoming deck successfully begins playing
    target.commit();
    this.activeDeck = toIdx;
    this.lastProgressTime = 0;
    this.lastProgressAt = performance.now();

    const fadeSec = Math.max(0.4, durationSec);

    if (this.graphReady && this.deckGains[fromIdx] && this.deckGains[toIdx] && this.ctx) {
      const ct = this.ctx.currentTime;
      const fromGain = this.deckGains[fromIdx]!.gain;
      const toGain = this.deckGains[toIdx]!.gain;
      fromGain.cancelScheduledValues(ct);
      toGain.cancelScheduledValues(ct);

      // Equal-power crossfade curves executed directly on the Web Audio rendering thread
      // so backgrounding the WebView (which pauses requestAnimationFrame) never freezes gain at 0.
      const outCurve = new Float32Array(CURVE_SAMPLES);
      const inCurve = new Float32Array(CURVE_SAMPLES);
      for (let i = 0; i < CURVE_SAMPLES; i++) {
        const t = i / (CURVE_SAMPLES - 1);
        outCurve[i] = Math.cos(t * Math.PI * 0.5);
        inCurve[i] = Math.sin(t * Math.PI * 0.5);
      }

      try {
        fromGain.setValueCurveAtTime(outCurve, ct, fadeSec);
        toGain.setValueCurveAtTime(inCurve, ct, fadeSec);
      } catch {
        fromGain.setValueAtTime(1, ct);
        fromGain.linearRampToValueAtTime(0, ct + fadeSec);
        toGain.setValueAtTime(0, ct);
        toGain.linearRampToValueAtTime(1, ct + fadeSec);
      }
    } else {
      const startTime = performance.now();
      const totalMs = fadeSec * 1000;
      this.crossfadeFallbackTimer = window.setInterval(() => {
        if (!this.crossfading || gen !== this.loadGeneration) {
          if (this.crossfadeFallbackTimer !== null) {
            window.clearInterval(this.crossfadeFallbackTimer);
            this.crossfadeFallbackTimer = null;
          }
          return;
        }
        const t = Math.min(1, (performance.now() - startTime) / totalMs);
        const vol = this.muted ? 0 : this.volume;
        fromDeck.volume = Math.cos(t * Math.PI * 0.5) * vol;
        toDeck.volume = Math.sin(t * Math.PI * 0.5) * vol;
      }, 60);
    }

    this.crossfadeTimer = window.setTimeout(() => {
      this.crossfadeTimer = null;
      if (this.crossfadeFallbackTimer !== null) {
        window.clearInterval(this.crossfadeFallbackTimer);
        this.crossfadeFallbackTimer = null;
      }
      if (gen !== this.loadGeneration) return;

      fromDeck.pause();
      fromDeck.removeAttribute('src');
      fromDeck.load();
      if (this.graphReady && this.deckGains[fromIdx] && this.deckGains[toIdx] && this.ctx) {
        const ct = this.ctx.currentTime;
        this.deckGains[fromIdx]!.gain.cancelScheduledValues(ct);
        this.deckGains[toIdx]!.gain.cancelScheduledValues(ct);
        this.deckGains[fromIdx]!.gain.setValueAtTime(0, ct);
        this.deckGains[toIdx]!.gain.setValueAtTime(1, ct);
        if (this.ctx.state !== 'running') {
          void this.ctx.resume().catch(() => undefined);
        }
      } else {
        const vol = this.muted ? 0 : this.volume;
        fromDeck.volume = 0;
        toDeck.volume = vol;
      }
      this.crossfading = false;
      this.setTransitioning(false);
    }, Math.round(fadeSec * 1000) + 120);
  }

  private cancelCrossfade() {
    if (this.crossfadeTimer !== null) {
      window.clearTimeout(this.crossfadeTimer);
      this.crossfadeTimer = null;
    }
    if (this.crossfadeFallbackTimer !== null) {
      window.clearInterval(this.crossfadeFallbackTimer);
      this.crossfadeFallbackTimer = null;
    }
    this.crossfading = false;
  }

  public async play(): Promise<void> {
    this.ensureAudioGraph();
    this.startKeepalive();
    await this.resumeContextNonBlocking(250);
    await this.decks[this.activeDeck].play();
    if (this.ctx && this.ctx.state !== 'running') {
      void this.ctx.resume().catch(() => undefined);
    }
  }

  public pause(): void {
    this.cancelCrossfade();
    this.clearStallTimer();
    this.setTransitioning(false);
    this.stopKeepalive();
    this.decks[this.activeDeck].pause();
  }

  public seek(seconds: number): void {
    const el = this.decks[this.activeDeck];
    if (Number.isFinite(seconds) && seconds >= 0) {
      el.currentTime = Math.min(seconds, Number.isFinite(el.duration) ? el.duration : seconds);
      this.lastProgressTime = el.currentTime;
      this.lastProgressAt = performance.now();
    }
  }

  public setVolume(vol: number) {
    this.volume = Math.max(0, Math.min(1, vol));
    const effective = this.muted ? 0 : this.volume;
    if (this.masterGainNode && this.ctx) {
      this.masterGainNode.gain.setTargetAtTime(effective, this.ctx.currentTime, 0.02);
    } else {
      this.decks[this.activeDeck].volume = effective;
    }
  }

  public setMuted(muted: boolean) {
    this.muted = muted;
    this.setVolume(this.volume);
  }

  public setPlaybackRate(rate: number) {
    this.playbackRate = Math.max(0.5, Math.min(2.0, rate));
    this.decks[0].playbackRate = this.playbackRate;
    this.decks[1].playbackRate = this.playbackRate;
  }

  public setCrossfadeSeconds(seconds: number) {
    this.crossfadeSeconds = Math.max(0, Math.min(12, Math.round(seconds)));
  }

  public updateEq(config: Partial<EqConfig>) {
    this.eqConfig = { ...this.eqConfig, ...config };
    this.applyEqConfig();
  }

  private applyEqConfig() {
    if (!this.graphReady || !this.ctx) return;
    const now = this.ctx.currentTime;
    const { enabled, bands, balance, limiterEnabled } = this.eqConfig;

    for (let i = 0; i < this.eqNodes.length; i++) {
      const targetGain = enabled ? Math.max(-12, Math.min(12, bands[i] ?? 0)) : 0;
      this.eqNodes[i].gain.setTargetAtTime(targetGain, now, 0.03);
    }

    if (this.preampNode) {
      const preampDb = enabled ? eqComputePreampDb(bands) : 0;
      const lin = Math.pow(10, preampDb / 20);
      this.preampNode.gain.setTargetAtTime(lin, now, 0.03);
    }

    if (this.pannerNode) {
      const pan = enabled ? Math.max(-1, Math.min(1, balance)) : 0;
      this.pannerNode.pan.setTargetAtTime(pan, now, 0.03);
    }

    if (this.limiterNode) {
      this.limiterNode.threshold.setTargetAtTime(limiterEnabled ? -0.15 : 0, now, 0.02);
      this.limiterNode.ratio.setTargetAtTime(limiterEnabled ? 20 : 1, now, 0.02);
    }
  }

  public getCurrentTime(): number {
    return this.decks[this.activeDeck].currentTime || 0;
  }

  public getDuration(): number {
    const d = this.decks[this.activeDeck].duration;
    return Number.isFinite(d) ? d : 0;
  }

  public isPlaying(): boolean {
    return !this.decks[this.activeDeck].paused;
  }

  public isTransitioning(): boolean {
    return this.transitioning;
  }

  public getSpectrumBars(numBars = 48): Float32Array {
    if (!this.analyserNode || this.decks[this.activeDeck].paused) {
      return new Float32Array(numBars);
    }
    this.analyserNode.getFloatTimeDomainData(this.timeDomainBuf);
    this.analyserNode.getByteFrequencyData(this.freqByteBuf);
    return computeWasmSpectrumBars(this.timeDomainBuf, numBars, this.freqByteBuf);
  }

  public getBandEnergies(): Float32Array {
    if (!this.analyserNode || this.decks[this.activeDeck].paused) {
      return new Float32Array(5);
    }
    this.analyserNode.getFloatTimeDomainData(this.timeDomainBuf);
    this.analyserNode.getByteFrequencyData(this.freqByteBuf);
    return computeWasmBandEnergies(this.timeDomainBuf, this.freqByteBuf);
  }

  public isCrossfading(): boolean {
    return this.crossfading;
  }
}

export const audioEngine = new DualDeckAudioEngine();
