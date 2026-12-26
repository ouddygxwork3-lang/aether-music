import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { FakeAudio, FakeAudioContext } from '../test/fakeAudio';

let engine: (typeof import('./engine'))['audioEngine'];
// Never runs its callback, like a WebView in the background.
const raf = vi.fn();

beforeEach(async () => {
  vi.useFakeTimers();
  vi.resetModules();
  FakeAudio.instances = [];
  FakeAudioContext.gains = [];
  FakeAudioContext.oscillators = [];
  raf.mockClear();
  vi.stubGlobal('Audio', FakeAudio);
  vi.stubGlobal('AudioContext', FakeAudioContext);
  vi.stubGlobal('requestAnimationFrame', raf);
  engine = (await import('./engine')).audioEngine;
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function deck(src: string): FakeAudio {
  const found = FakeAudio.instances.find((d) => d.src === src);
  if (!found) throw new Error(`no deck is playing ${src}`);
  return found;
}

function nearEnd(d: FakeAudio) {
  d.duration = 200;
  d.currentTime = 197;
  d.dispatchEvent(new Event('timeupdate'));
}

test('switching tracks never reports a user pause', async () => {
  const states: boolean[] = [];
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onPlayStateChange: (p) => states.push(p) });
  await engine.loadAndPlay('/b');
  expect(states).toEqual([true]);
  expect(engine.isPlaying()).toBe(true);
});

test('keepalive oscillator survives a track switch and stops on user pause', async () => {
  await engine.loadAndPlay('/a');
  await engine.loadAndPlay('/b');
  expect(FakeAudioContext.oscillators).toHaveLength(1);
  expect(FakeAudioContext.oscillators[0].stop).not.toHaveBeenCalled();
  engine.pause();
  expect(FakeAudioContext.oscillators[0].stop).toHaveBeenCalledTimes(1);
});

test('crossfade completes without requestAnimationFrame', async () => {
  const commit = vi.fn();
  engine.setCrossfadeSeconds(6);
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onCrossfadeRequest: () => ({ url: '/b', commit }) });
  const a = deck('/a');
  nearEnd(a);
  await vi.advanceTimersByTimeAsync(0);
  expect(commit).toHaveBeenCalledTimes(1);
  expect(engine.isCrossfading()).toBe(true);
  const faded = FakeAudioContext.gains.filter((g) => g.gain.setValueCurveAtTime.mock.calls.length === 1);
  expect(faded).toHaveLength(2);

  await vi.advanceTimersByTimeAsync(6120);
  expect(engine.isCrossfading()).toBe(false);
  expect(engine.isTransitioning()).toBe(false);
  expect(a.src).toBe('');
  expect(deck('/b').paused).toBe(false);
  expect(raf).not.toHaveBeenCalled();
});

test('failed crossfade keeps the current track playing', async () => {
  const commit = vi.fn();
  engine.setCrossfadeSeconds(6);
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onCrossfadeRequest: () => ({ url: '/b', commit }) });
  const a = deck('/a');
  FakeAudio.instances.find((d) => d !== a)!.play = async () => {
    throw new Error('403');
  };
  nearEnd(a);
  await vi.advanceTimersByTimeAsync(0);
  expect(commit).not.toHaveBeenCalled();
  expect(engine.isPlaying()).toBe(true);
  expect(engine.isCrossfading()).toBe(false);
});

test('reports a stall after 12s without progress', async () => {
  const onStall = vi.fn();
  await engine.loadAndPlay('/a');
  engine.setCallbacks({ onStall });
  deck('/a').dispatchEvent(new Event('waiting'));
  await vi.advanceTimersByTimeAsync(11_999);
  expect(onStall).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(onStall).toHaveBeenCalledTimes(1);
});

test('the playback speed stays on for the next song', async () => {
  engine.setPlaybackRate(1.5);
  await engine.loadAndPlay('/a');
  expect(deck('/a').playbackRate).toBe(1.5);
  await engine.loadAndPlay('/b');
  expect(deck('/b').playbackRate).toBe(1.5);
});
