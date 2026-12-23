import {
  CANONICAL_EQ_DEFAULT_QS,
  CANONICAL_EQ_FREQS,
  computeWasmBandEnergies,
  computeWasmSpectrumBars,
  eqComputePreampDb,
  initWasmDsp,
} from '../lib/wasmDsp';

export interface AudioEngineCallbacks {
  onTimeUpdate: (currentTimeSec: number, durationSec: number) => void;
  onEnded: () => void;
  onPlayStateChange: (playing: boolean) => void;
  onBufferingChange: (buffering: boolean) => void;
  onError: (message: string) => void;
  onCrossfadeRequest: () => string | null; // returns next track stream URL if available for Automix
}

export interface EqConfig {
  enabled: boolean;
  bands: number[];
  balance: number;
  limiterEnabled: boolean;
}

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

  private timeDomainBuf = new Float32Array(1024);
  private freqByteBuf = new Uint8Array(512);

  private callbacks: Partial<AudioEngineCallbacks> = {};
  private volume = 0.9;
  private muted = false;
  private playbackRate = 1.0;
  private crossfadeSeconds = 0;
  private crossfading = false;
  private crossfadeRaf = 0;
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
      this.callbacks.onTimeUpdate?.(cur, dur);

      // Automix Crossfade trigger
      if (
        this.crossfadeSeconds > 0 &&
        !this.crossfading &&
        !el.paused &&
        dur > this.crossfadeSeconds + 4 &&
        dur - cur <= this.crossfadeSeconds
      ) {
        const nextUrl = this.callbacks.onCrossfadeRequest?.();
        if (nextUrl) {
          void this.performCrossfade(nextUrl, this.crossfadeSeconds);
        }
      }
    });

    el.addEventListener('ended', () => {
      if (index !== this.activeDeck) return;
      if (this.crossfading) return;
      this.callbacks.onEnded?.();
    });

    el.addEventListener('play', () => {
      if (index === this.activeDeck) this.callbacks.onPlayStateChange?.(true);
    });

    el.addEventListener('pause', () => {
      if (index === this.activeDeck && !this.crossfading) {
        this.callbacks.onPlayStateChange?.(false);
      }
    });

    el.addEventListener('waiting', () => {
      if (index === this.activeDeck) this.callbacks.onBufferingChange?.(true);
    });

    el.addEventListener('playing', () => {
      if (index === this.activeDeck) this.callbacks.onBufferingChange?.(false);
    });

    el.addEventListener('canplay', () => {
      if (index === this.activeDeck) this.callbacks.onBufferingChange?.(false);
    });

    el.addEventListener('error', () => {
      if (index !== this.activeDeck) return;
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
      if (this.ctx && this.ctx.state === 'suspended') {
        void this.ctx.resume().catch(() => undefined);
      }
      return;
    }

    try {
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return;

      const ctx = new AudioCtx();
      this.ctx = ctx;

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
    this.cancelCrossfade();
    this.ensureAudioGraph();

    const deck = this.decks[this.activeDeck];
    const otherDeck = this.decks[this.activeDeck === 0 ? 1 : 0];
    otherDeck.pause();
    otherDeck.removeAttribute('src');
    otherDeck.load();

    if (this.deckGains[0] && this.deckGains[1] && this.ctx) {
      const now = this.ctx.currentTime;
      this.deckGains[this.activeDeck]!.gain.setValueAtTime(1, now);
      this.deckGains[this.activeDeck === 0 ? 1 : 0]!.gain.setValueAtTime(0, now);
    }

    this.callbacks.onBufferingChange?.(true);
    deck.src = url;
    deck.playbackRate = this.playbackRate;
    deck.load();

    if (autoPlay) {
      if (this.ctx && this.ctx.state === 'suspended') {
        await this.ctx.resume().catch(() => undefined);
      }
      try {
        await deck.play();
      } catch (err) {
        this.callbacks.onBufferingChange?.(false);
        this.callbacks.onPlayStateChange?.(false);
        throw err;
      }
    }
  }

  private async performCrossfade(nextUrl: string, durationSec: number): Promise<void> {
    this.crossfading = true;
    const fromIdx = this.activeDeck;
    const toIdx: 0 | 1 = fromIdx === 0 ? 1 : 0;
    const fromDeck = this.decks[fromIdx];
    const toDeck = this.decks[toIdx];

    toDeck.src = nextUrl;
    toDeck.playbackRate = this.playbackRate;
    toDeck.load();

    try {
      if (this.ctx && this.ctx.state === 'suspended') {
        await this.ctx.resume().catch(() => undefined);
      }
      await toDeck.play();
    } catch {
      this.crossfading = false;
      return;
    }

    this.activeDeck = toIdx;
    const startTime = performance.now();
    const totalMs = Math.max(400, durationSec * 1000);

    const step = (now: number) => {
      const t = Math.min(1, (now - startTime) / totalMs);
      // Equal-power crossfade curve (§5.1): cos(t * pi/2) / sin(t * pi/2)
      const outGain = Math.cos(t * Math.PI * 0.5);
      const inGain = Math.sin(t * Math.PI * 0.5);

      if (this.graphReady && this.deckGains[fromIdx] && this.deckGains[toIdx] && this.ctx) {
        const ct = this.ctx.currentTime;
        this.deckGains[fromIdx]!.gain.setTargetAtTime(outGain, ct, 0.02);
        this.deckGains[toIdx]!.gain.setTargetAtTime(inGain, ct, 0.02);
      } else {
        const vol = this.muted ? 0 : this.volume;
        fromDeck.volume = outGain * vol;
        toDeck.volume = inGain * vol;
      }

      if (t < 1 && this.crossfading) {
        this.crossfadeRaf = requestAnimationFrame(step);
      } else {
        fromDeck.pause();
        fromDeck.removeAttribute('src');
        fromDeck.load();
        if (this.graphReady && this.deckGains[fromIdx] && this.deckGains[toIdx] && this.ctx) {
          const ct = this.ctx.currentTime;
          this.deckGains[fromIdx]!.gain.setValueAtTime(0, ct);
          this.deckGains[toIdx]!.gain.setValueAtTime(1, ct);
        }
        this.crossfading = false;
      }
    };

    this.crossfadeRaf = requestAnimationFrame(step);
  }

  private cancelCrossfade() {
    if (this.crossfadeRaf) {
      cancelAnimationFrame(this.crossfadeRaf);
      this.crossfadeRaf = 0;
    }
    this.crossfading = false;
  }

  public async play(): Promise<void> {
    this.ensureAudioGraph();
    if (this.ctx && this.ctx.state === 'suspended') {
      await this.ctx.resume().catch(() => undefined);
    }
    await this.decks[this.activeDeck].play();
  }

  public pause(): void {
    this.decks[this.activeDeck].pause();
  }

  public seek(seconds: number): void {
    const el = this.decks[this.activeDeck];
    if (Number.isFinite(seconds) && seconds >= 0) {
      el.currentTime = Math.min(seconds, Number.isFinite(el.duration) ? el.duration : seconds);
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
