import { vi } from 'vitest';

/** Minimal Web Audio / HTMLAudioElement stand-ins: just enough surface for `audio/engine.ts`. */

class FakeParam {
  value = 0;
  cancelScheduledValues = vi.fn();
  setValueAtTime = vi.fn((v: number) => {
    this.value = v;
  });
  linearRampToValueAtTime = vi.fn();
  setTargetAtTime = vi.fn();
  setValueCurveAtTime = vi.fn();
}

export class FakeNode {
  gain = new FakeParam();
  frequency = new FakeParam();
  Q = new FakeParam();
  pan = new FakeParam();
  threshold = new FakeParam();
  knee = new FakeParam();
  ratio = new FakeParam();
  attack = new FakeParam();
  release = new FakeParam();
  type = '';
  fftSize = 1024;
  frequencyBinCount = 512;
  smoothingTimeConstant = 0;
  connect = vi.fn();
  disconnect = vi.fn();
  start = vi.fn();
  stop = vi.fn();
}

export class FakeAudioContext {
  static gains: FakeNode[] = [];
  static oscillators: FakeNode[] = [];

  state = 'running';
  currentTime = 0;
  destination = new FakeNode();
  onstatechange: (() => void) | null = null;
  resume = vi.fn(async () => undefined);

  createGain() {
    const node = new FakeNode();
    FakeAudioContext.gains.push(node);
    return node;
  }
  createOscillator() {
    const node = new FakeNode();
    FakeAudioContext.oscillators.push(node);
    return node;
  }
  createStereoPanner() {
    return new FakeNode();
  }
  createDynamicsCompressor() {
    return new FakeNode();
  }
  createAnalyser() {
    return new FakeNode();
  }
  createBiquadFilter() {
    return new FakeNode();
  }
  createMediaElementSource() {
    return new FakeNode();
  }
}

export class FakeAudio extends EventTarget {
  static instances: FakeAudio[] = [];

  src = '';
  crossOrigin = '';
  preload = '';
  volume = 1;
  playbackRate = 1;
  defaultPlaybackRate = 1;
  currentTime = 0;
  duration = NaN;
  paused = true;
  ended = false;
  readyState = 4;
  error = null;

  constructor() {
    super();
    FakeAudio.instances.push(this);
  }
  load() {
    this.playbackRate = this.defaultPlaybackRate;
    this.currentTime = 0;
  }
  removeAttribute(name: string) {
    if (name === 'src') this.src = '';
  }
  async play() {
    this.paused = false;
    this.dispatchEvent(new Event('play'));
    this.dispatchEvent(new Event('playing'));
  }
  pause() {
    if (this.paused) return;
    this.paused = true;
    this.dispatchEvent(new Event('pause'));
  }
}
