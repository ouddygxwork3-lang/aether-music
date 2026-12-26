import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { PlayerProvider } from '../store/PlayerContext';
import { cleanUpApp, clickButton, container, renderApp, stubAndroidApp } from '../test/androidApp';
import type { Track } from '../types/api';
import { SearchPage } from './SearchPage';

vi.mock('../audio/engine', () => ({
  audioEngine: new Proxy({}, { get: () => vi.fn(async () => undefined) }),
}));

afterEach(cleanUpApp);

const RECENT = '/api/state/recent_searches';
const found = (titles: string[], continuation: string | null = null) => ({
  query: 'q',
  filter: 'all',
  topResult: null,
  tracks: titles.map(
    (title) => ({ videoId: title, title, artist: '', durationMs: 1000, source: 'youtube' }) as Track
  ),
  albums: [],
  artists: [],
  playlists: [],
  continuation,
});

const open = (responses: Record<string, unknown>) =>
  renderApp(
    <PlayerProvider>
      <SearchPage />
    </PlayerProvider>,
    responses
  );

async function search(text: string) {
  const input = container.querySelector('input')!;
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, text);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await act(async () =>
    container.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  );
}

const buttons = () => [...container.querySelectorAll('button')].map((b) => b.textContent);
const songTitles = () =>
  [...container.querySelectorAll('.group.relative span.truncate.font-semibold')].map((el) => el.textContent);

/** The phone's own server, which outlives `localStorage` there. */
function phoneState(value: unknown) {
  const server = { value, writes: 0 };
  const respond = (init?: RequestInit) => {
    if (init?.method === 'PUT') {
      server.value = JSON.parse(init.body as string).value;
      server.writes += 1;
    }
    return Response.json({ value: server.value });
  };
  return { server, respond };
}

test('the app gets recent searches back from the phone, and keeps new ones there', async () => {
  stubAndroidApp();
  const { server, respond } = phoneState(['bodyslam']);
  await open({ [RECENT]: respond, '/api/search': found(['Song']) });
  expect(buttons()).toContain('bodyslam');

  await search('palmy');
  expect(server.value).toEqual(['palmy', 'bodyslam']);

  await act(async () => container.querySelector<HTMLButtonElement>('[aria-label="Clear search"]')!.click());
  await clickButton('Clear History');
  expect(server.value).toEqual([]);
});

test('a browser keeps recent searches to itself', async () => {
  const { server, respond } = phoneState(['from another device']);
  await open({ [RECENT]: respond, '/api/search': found(['Song']) });
  expect(buttons()).not.toContain('from another device');
  await search('palmy');
  expect(server.writes).toBe(0);
  expect(JSON.parse(localStorage.getItem('aether.recent_searches.v1')!)).toEqual(['palmy']);
});

test('the app on a shared server keeps recent searches to itself', async () => {
  stubAndroidApp();
  window.AetherNative!.getRemoteServerUrl = () => 'https://music.example.com';
  const { server, respond } = phoneState(['from another device']);
  await open({ [RECENT]: respond, '/api/search': found(['Song']) });
  expect(buttons()).not.toContain('from another device');
  await search('palmy');
  expect(server.writes).toBe(0);
});

test('more results are added below, each song once', async () => {
  const pages = [found(['one', 'two'], 'token'), found(['two', 'three'])];
  await open({ '/api/search': () => Response.json(pages.shift()) });
  await search('q');
  expect(songTitles()).toEqual(['one', 'two']);

  await clickButton('Load more');
  expect(songTitles()).toEqual(['one', 'two', 'three']);
  expect(vi.mocked(fetch).mock.lastCall![0]).toBe('/api/search?q=q&filter=all&continuation=token');
  expect(buttons()).not.toContain('Load more');
});
