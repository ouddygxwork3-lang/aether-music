import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { cleanUpApp, container, renderApp, stubAndroidApp, toasts } from '../test/androidApp';
import { PlaylistExportLink } from './PlaylistExportLink';

afterEach(cleanUpApp);

const exportPath = '/api/library/playlists/p%2F1/export';
const playlist = { id: 'p/1', name: 'เพลงโปรด' };
const m3u8 = () => new Response('#EXTM3U\n', { headers: { 'content-type': 'audio/x-mpegurl; charset=utf-8' } });

async function open(format: 'json' | 'm3u8', answer: () => Response, name = playlist.name) {
  await renderApp(
    <PlaylistExportLink playlist={{ ...playlist, name }} format={format}>Export</PlaylistExportLink>,
    { [exportPath]: answer }
  );
}

/** Returns whether the browser is still allowed to follow the link. */
async function clickLink(): Promise<boolean> {
  let followed = false;
  const afterReact = (e: Event) => {
    followed = !e.defaultPrevented;
    e.preventDefault(); // jsdom cannot navigate
  };
  document.addEventListener('click', afterReact, { once: true });
  await act(async () => container.querySelector('a')!.click());
  return followed;
}

const exportRequests = () => vi.mocked(fetch).mock.calls.map(([url]) => url).filter((url) => String(url).includes('/export'));

test('in the app, the playlist is fetched and saved under its own name', async () => {
  const saveFile = stubAndroidApp();
  await open('m3u8', m3u8);
  expect(await clickLink()).toBe(false);
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());
  expect(exportRequests()).toEqual([`${exportPath}?format=m3u8`]);
  const [requestId, ...file] = saveFile.mock.calls[0];
  expect(file).toEqual(['เพลงโปรด.m3u8', expect.stringMatching(/^audio\/x-mpegurl/), 'I0VYVE0zVQo=']);
  expect(toasts()).toEqual([]);

  await act(async () => window.__aetherFileSaveResult?.({ requestId, status: 'saved' }));
  expect(toasts()).toEqual(['File saved']);
});

test('a long playlist name does not push out the extension', async () => {
  const saveFile = stubAndroidApp();
  await open('json', () => Response.json({}), 'x'.repeat(160));
  await clickLink();
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());
  expect(saveFile.mock.calls[0][1]).toBe(`${'x'.repeat(80)}.aether.json`);
});

test('in the app, a failed fetch is reported and saves nothing', async () => {
  const saveFile = stubAndroidApp();
  await open('json', () => Response.json({}, { status: 500 }));
  await clickLink();
  await vi.waitFor(() => expect(toasts()).toEqual(['Could not save the file']));
  expect(saveFile).not.toHaveBeenCalled();
});

test('in a browser, it stays a plain download link', async () => {
  await open('m3u8', m3u8);
  const link = container.querySelector('a')!;
  expect(link.getAttribute('href')).toBe(`${exportPath}?format=m3u8`);
  expect(link.hasAttribute('download')).toBe(true);
  expect(await clickLink()).toBe(true);
  expect(exportRequests()).toEqual([]);
});
