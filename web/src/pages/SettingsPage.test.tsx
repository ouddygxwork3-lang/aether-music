import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { cleanUpApp, clickButton, container, renderApp, stubAndroidApp, toasts } from '../test/androidApp';
import { SettingsPage } from './SettingsPage';

const track = { videoId: 'abc123', title: 'เพลงโปรด', artist: 'ศิลปิน' };
const playlist = { id: 'p1', name: 'Road trip', description: '', tracks: [{ entryId: 'e1', track }] };

const responses: Record<string, unknown> = {
  '/api/library/likes': { tracks: [track], likedIds: [track.videoId] },
  '/api/library/playlists': { playlists: [{ id: 'p1', name: 'Road trip' }] },
  '/api/library/playlists/p1': { playlist },
  '/api/library/history': { entries: [] },
  '/api/local/tracks': { tracks: [] },
  '/api/settings': { language: 'en' },
};

afterEach(cleanUpApp);

test.each([
  ['saved', 'File saved'],
  ['cancelled', 'File not saved'],
  ['failed', 'Could not save the file'],
] as const)('in the app, "%s" is what decides the message', async (status, message) => {
  const saveFile = stubAndroidApp();
  await renderApp(<SettingsPage />, responses);
  await clickButton('Export Full Backup JSON');
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());
  expect(toasts()).toEqual([]);

  const [requestId, fileName, mimeType, base64] = saveFile.mock.calls[0];
  expect(fileName).toMatch(/^rinoto-library-backup-\d{4}-\d\d-\d\d\.json$/);
  expect(mimeType).toBe('application/json');
  const backup = JSON.parse(Buffer.from(base64, 'base64').toString('utf8'));
  expect(backup).toMatchObject({ format: 'rinoto-backup-v1', likes: [track], playlists: [playlist] });

  await act(async () => window.__aetherFileSaveResult?.({ requestId, status }));
  expect(toasts()).toEqual([message]);
});

test('in a browser, the backup is still a normal download', async () => {
  URL.createObjectURL = vi.fn(() => 'blob:backup');
  URL.revokeObjectURL = vi.fn();
  const downloads: string[] = [];
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
    downloads.push(`${this.href} ${this.download.replace(/\d/g, '0')}`);
  });
  await renderApp(<SettingsPage />, responses);
  await clickButton('Export Full Backup JSON');
  await vi.waitFor(() => expect(toasts()).toEqual(['Export Full Backup JSON']));
  expect(downloads).toEqual(['blob:backup rinoto-library-backup-0000-00-00.json']);
});

test('the backup leaves out the translation API key but keeps the other settings', async () => {
  const saveFile = stubAndroidApp();
  await renderApp(<SettingsPage />, {
    ...responses,
    '/api/settings': { language: 'en', crossfadeSeconds: 5, translateApiKey: 'test-key' },
  });
  await clickButton('Export Full Backup JSON');
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());
  const content = Buffer.from(saveFile.mock.calls[0][3], 'base64').toString('utf8');
  expect(JSON.parse(content).settings).toMatchObject({ language: 'en', crossfadeSeconds: 5 });
  expect(content).not.toContain('test-key');
  expect(content).not.toContain('translateApiKey');
});

const posted = (path: string) =>
  vi.mocked(fetch).mock.calls
    .filter(([url, init]) => url === path && init?.method === 'POST')
    .map(([, init]) => JSON.parse(String(init!.body)));

async function restore(content: string) {
  const input = container.querySelector<HTMLInputElement>('input[type=file]')!;
  Object.defineProperty(input, 'files', { configurable: true, value: [new File([content], 'backup.json')] });
  await act(async () => input.dispatchEvent(new Event('change', { bubbles: true })));
  await vi.waitFor(() => expect(toasts()).toHaveLength(1));
}

/** Accepts everything except video IDs and playlist names that start with "bad". */
const server = {
  ...responses,
  '/api/library/likes': (init?: RequestInit) => {
    if (init?.method !== 'POST') return Response.json({ tracks: [], likedIds: [] });
    const { videoId } = JSON.parse(String(init.body)).track;
    return Response.json({ liked: true, videoId }, { status: videoId.startsWith('bad') ? 400 : 200 });
  },
  '/api/library/playlists': (init?: RequestInit) => {
    if (init?.method !== 'POST') return Response.json({ playlists: [] });
    const { name, tracks } = JSON.parse(String(init.body));
    if (!name || name.startsWith('bad')) return Response.json({}, { status: 400 });
    const kept = tracks.filter((tr: { videoId: string }) => !tr.videoId.startsWith('bad'));
    return Response.json({ playlist: { id: 'new', name, tracks: kept.map((tr: unknown) => ({ track: tr })) } });
  },
};

test.each(['rinoto-backup-v1', 'aether-backup-v1'] as const)(
  'restoring a whole %s backup sends every item and reports success',
  async (format) => {
    await renderApp(<SettingsPage />, server);
    await restore(JSON.stringify({ format, likes: [track], playlists: [playlist] }));
    expect(toasts()).toEqual(['Backup restored successfully']);
    expect(posted('/api/library/likes')).toEqual([{ track }]);
    expect(posted('/api/library/playlists')).toEqual([{ name: 'Road trip', description: '', tracks: [track] }]);
  }
);

test('restoring counts rejected likes, rejected playlists and songs the server left out', async () => {
  const bad = { ...track, videoId: 'bad1' };
  await renderApp(<SettingsPage />, server);
  await restore(JSON.stringify({
    format: 'aether-backup-v1',
    likes: [bad, track],
    playlists: [
      { name: 'bad list', tracks: [{ track }] },
      { name: 'Short list', tracks: [{ track }, { track: bad }, { track: bad }] },
      null,
      playlist,
    ],
  }));
  expect(toasts()).toEqual(['Some items could not be restored (5)']);
  expect(posted('/api/library/playlists').map((p) => p.name)).toEqual(['bad list', 'Short list', 'Road trip']);
});

test.each(['{}', 'null', 'not json', '{"format":"aether-playlist-v1","likes":[{"videoId":"x"}]}'])(
  'refuses a file that is not a backup: %s',
  async (content) => {
    await renderApp(<SettingsPage />, server);
    await restore(content);
    expect(toasts()).toEqual(['This is not a Rinoto backup file']);
    expect(posted('/api/library/likes')).toEqual([]);
  }
);

test('a server address that the app refuses is explained', async () => {
  stubAndroidApp();
  window.AetherNative!.setRemoteServerUrl = () => false;
  await renderApp(<SettingsPage />, responses);
  expect(container.querySelector<HTMLInputElement>('input[type="url"]')!.placeholder).toMatch(/^https:/);
  await clickButton('Save');
  expect(toasts()).toEqual(['The server address must start with https://']);
});
