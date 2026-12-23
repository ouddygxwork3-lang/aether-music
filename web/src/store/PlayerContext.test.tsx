import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { cleanUpApp, renderApp, stubAndroidApp } from '../test/androidApp';
import type { Track } from '../types/api';
import { PlayerProvider, usePlayer } from './PlayerContext';

vi.mock('../audio/engine', () => ({
  audioEngine: new Proxy({}, { get: () => vi.fn(async () => undefined) }),
}));

afterEach(cleanUpApp);

const songs = ['a', 'b', 'c'].map(
  (videoId) => ({ videoId, title: videoId, artist: '', durationMs: 60_000, source: 'local' }) as Track
);

/** What the lock screen was last told about its Next button, as `player` sees it. */
async function openPlayer() {
  stubAndroidApp();
  const updateMetadata = vi.fn((_json: string) => undefined);
  Object.assign(window.AetherNative!, { updateMetadata });
  let player!: ReturnType<typeof usePlayer>;
  const Probe = () => {
    player = usePlayer();
    return null;
  };
  await renderApp(
    <PlayerProvider>
      <Probe />
    </PlayerProvider>
  );
  return {
    player: () => player,
    canSkipNext: () => JSON.parse(updateMetadata.mock.lastCall![0]).canSkipNext as boolean,
  };
}

test('the lock screen offers Next until the last song of the queue', async () => {
  const { player, canSkipNext } = await openPlayer();
  await act(async () => player().playTrack(songs[0], songs, 0));
  expect(canSkipNext()).toBe(true);
  await act(async () => player().playQueueAt(2));
  expect(canSkipNext()).toBe(false);
});

test('with shuffle on, the lock screen offers Next on the last song too', async () => {
  const { player, canSkipNext } = await openPlayer();
  await act(async () => player().playTrack(songs[2], songs, 2));
  expect(canSkipNext()).toBe(false);
  await act(async () => player().toggleShuffle());
  expect(canSkipNext()).toBe(true);
});

test('shuffle cannot offer Next when the queue holds one song', async () => {
  const { player, canSkipNext } = await openPlayer();
  await act(async () => player().playTrack(songs[0], [songs[0]], 0));
  await act(async () => player().toggleShuffle());
  expect(canSkipNext()).toBe(false);
});
