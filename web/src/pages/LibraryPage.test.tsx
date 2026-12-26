import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { PlayerProvider } from '../store/PlayerContext';
import { cleanUpApp, clickButton, container, renderApp } from '../test/androidApp';
import type { HistoryEntry } from '../types/api';
import { LibraryPage } from './LibraryPage';
import { LocalMusicPage } from './LocalMusicPage';

vi.mock('../audio/engine', () => ({
  audioEngine: new Proxy({}, { get: () => vi.fn(async () => undefined) }),
}));

afterEach(cleanUpApp);

const play = (id: number, title: string) =>
  ({ id, playedAt: '2026-01-01T00:00:00Z', track: { videoId: title, title, artist: '' } }) as HistoryEntry;

async function openHistory(responses: Record<string, unknown>) {
  await renderApp(
    <PlayerProvider>
      <LibraryPage />
    </PlayerProvider>,
    responses
  );
  await clickButton('Listening History(2)');
}

const titles = () => [...container.querySelectorAll('span.truncate.font-semibold')].map((el) => el.textContent);
const openFirstMenu = () =>
  act(async () => container.querySelector<HTMLButtonElement>('[aria-label="Track options"]')!.click());

test('one song can be removed from the history', async () => {
  let entries = [play(2, 'embarrassing'), play(1, 'fine')];
  const methods: string[] = [];
  await openHistory({
    '/api/library/history': () => Response.json({ entries }),
    '/api/library/history/2': (init?: RequestInit) => {
      methods.push(init!.method!);
      entries = entries.slice(1);
      return Response.json({ deleted: true });
    },
  });
  expect(titles()).toEqual(['embarrassing', 'fine']);
  await openFirstMenu();
  await clickButton('Remove from History');
  expect(methods).toEqual(['DELETE']);
  expect(titles()).toEqual(['fine']);
});

test('a song that could not be removed stays in the history', async () => {
  await openHistory({
    '/api/library/history': { entries: [play(2, 'embarrassing'), play(1, 'fine')] },
  });
  await openFirstMenu();
  await clickButton('Remove from History');
  expect(titles()).toEqual(['embarrassing', 'fine']);
});

test('the file pickers offer every format the server accepts', async () => {
  await renderApp(
    <PlayerProvider>
      <LocalMusicPage />
      <LibraryPage />
    </PlayerProvider>
  );
  await clickButton('Local Files(0)');
  const pickers = [...container.querySelectorAll<HTMLInputElement>('input[accept*="audio/"]')];
  expect(pickers).toHaveLength(2);
  for (const picker of pickers) {
    expect(picker.accept.split(',')).toEqual(
      expect.arrayContaining(['.mp3', '.flac', '.wav', '.ogg', '.opus', '.m4a'])
    );
  }
});
