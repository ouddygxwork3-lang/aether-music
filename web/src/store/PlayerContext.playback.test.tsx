import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { FakeAudio, FakeAudioContext } from '../test/fakeAudio';
import type { Track } from '../types/api';

/** The real player on the real audio engine; only the browser's audio and the server are fakes. */

type Player = ReturnType<(typeof import('./PlayerContext'))['usePlayer']>;
let app: typeof import('../test/androidApp');
let player: Player;
let requests: Array<{ method: string; path: string; body?: Record<string, unknown> }>;

const song = (videoId: string) =>
  ({ videoId, title: videoId, artist: '', durationMs: 240_000, source: 'youtube' }) as Track;
const songs = ['aaa', 'bbb', 'ccc'].map(song);

beforeEach(async () => {
  vi.resetModules();
  FakeAudio.instances = [];
  requests = [];
  vi.stubGlobal('Audio', FakeAudio);
  vi.stubGlobal('AudioContext', FakeAudioContext);
  app = await import('../test/androidApp');
});

afterEach(async () => {
  await app.cleanUpApp();
  vi.useRealTimers();
});

async function openPlayer(settings: Record<string, unknown> = {}) {
  const { PlayerProvider, usePlayer } = await import('./PlayerContext');
  const Probe = () => {
    player = usePlayer();
    return null;
  };
  const answer = (path: string, body: unknown) => [
    path,
    (init?: RequestInit) => {
      const sent = init?.body ? JSON.parse(init.body as string) : undefined;
      requests.push({ method: init?.method ?? 'GET', path, body: sent });
      return Response.json(body);
    },
  ];
  await app.renderApp(
    <PlayerProvider>
      <Probe />
    </PlayerProvider>,
    Object.fromEntries([
      answer('/api/settings', { language: 'en', ...settings }),
      answer('/api/library/history', { id: 7, playedAt: '', entries: [] }),
      answer('/api/library/history/7', { updated: true }),
      ...songs.map((track, i) =>
        answer(`/api/track/${track.videoId}`, {
          track,
          stream: { bitrateKbps: 100 + i, sourceTier: 'ios' },
          radio: [],
        })
      ),
    ])
  );
  vi.useFakeTimers();
}

const deck = () => FakeAudio.instances.find((d) => d.src && !d.paused)!;

/** Lets the current song play on, reporting its position four times a second as browsers do. */
async function listen(seconds: number, on = deck()) {
  on.duration = 240;
  for (let i = 0; i < seconds * 4; i++) {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(250);
      on.currentTime += 0.25 * on.playbackRate;
      on.dispatchEvent(new Event('timeupdate'));
    });
  }
}

const sentTo = (method: string, path: string) =>
  requests.filter((r) => r.method === method && r.path === path);
const lastSavedSeconds = () => {
  const saved = [...sentTo('POST', '/api/library/history'), ...sentTo('PATCH', '/api/library/history/7')];
  return (saved.at(-1)?.body?.playedMs as number) / 1000;
};

test('15 seconds of a 4-minute song count as 15 seconds', async () => {
  await openPlayer();
  await act(async () => player.playTrack(songs[0], songs, 0));
  await listen(11);
  expect(sentTo('POST', '/api/library/history')).toHaveLength(0);
  await listen(4);
  expect(sentTo('POST', '/api/library/history')).toHaveLength(1);
  await act(async () => player.nextTrack());
  expect(Math.abs(lastSavedSeconds() - 15)).toBeLessThan(1);
});

test('skipped parts and pauses do not count', async () => {
  await openPlayer();
  await act(async () => player.playTrack(songs[0], songs, 0));
  await listen(5);
  await act(async () => player.seek(200));
  await listen(9);
  await act(async () => player.togglePlayPause());
  expect(Math.abs(lastSavedSeconds() - 14)).toBeLessThan(1);

  const paused = FakeAudio.instances.find((d) => d.src)!;
  await act(async () => vi.advanceTimersByTimeAsync(600_000));
  await act(async () => player.seek(100));
  await act(async () => paused.dispatchEvent(new Event('timeupdate')));
  await act(async () => player.togglePlayPause());
  await listen(6);
  await act(async () => player.togglePlayPause());
  expect(Math.abs(lastSavedSeconds() - 20)).toBeLessThan(1);
  expect(sentTo('POST', '/api/library/history')).toHaveLength(1);
});

test('the time counts even if the app is closed in the middle of a song', async () => {
  await openPlayer();
  await act(async () => player.playTrack(songs[0], songs, 0));
  await listen(120);
  expect(lastSavedSeconds()).toBeGreaterThan(90);
  expect(lastSavedSeconds()).toBeLessThanOrEqual(120);
});

test('each repeat of a song is a play of its own', async () => {
  await openPlayer();
  await act(async () => player.playTrack(songs[0], songs, 0));
  await act(async () => player.cycleRepeat());
  await act(async () => player.cycleRepeat());
  expect(player.repeatMode).toBe('one');
  await listen(13);
  await act(async () => player.nextTrack());
  await listen(13);
  expect(sentTo('POST', '/api/library/history')).toHaveLength(2);
});

test('the playback speed is restored and saved', async () => {
  await openPlayer({ playbackSpeed: 1.25 });
  expect(player.playbackRate).toBe(1.25);
  await act(async () => player.playTrack(songs[0], songs, 0));
  expect(deck().playbackRate).toBe(1.25);

  await act(async () => player.setPlaybackRate(1.5));
  expect(deck().playbackRate).toBe(1.5);
  await act(async () => vi.advanceTimersByTimeAsync(500));
  expect(sentTo('PUT', '/api/settings').at(-1)?.body).toEqual({ playbackSpeed: 1.5 });
});

async function crossfadeToNextSong() {
  const from = deck();
  from.duration = 240;
  from.currentTime = 226;
  await listen(9, from);
  expect(player.currentTrack).not.toBe(songs[0]);
}

test('after a crossfade the quality badge belongs to the new song', async () => {
  await openPlayer({ crossfadeSeconds: 6 });
  await act(async () => player.playTrack(songs[0], songs, 0));
  expect(player.streamInfo?.bitrateKbps).toBe(100);
  await crossfadeToNextSong();
  expect(player.currentTrack).toBe(songs[1]);
  expect(player.streamInfo?.bitrateKbps).toBe(101);
  expect(sentTo('GET', '/api/track/bbb')).toHaveLength(1);
});

test('with shuffle on, the song that was looked up ahead is the one that plays', async () => {
  await openPlayer({ crossfadeSeconds: 6 });
  await act(async () => player.toggleShuffle());
  await act(async () => player.playTrack(songs[0], songs, 0));
  requests = [];
  await crossfadeToNextSong();
  const lookedUp = requests.filter((r) => r.path.startsWith('/api/track/')).map((r) => r.path);
  expect(lookedUp).toEqual([`/api/track/${player.currentTrack!.videoId}`]);
});
