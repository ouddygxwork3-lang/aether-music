import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { cleanUpApp, clickButton, renderApp, stubAndroidApp, toasts } from '../test/androidApp';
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
  expect(fileName).toMatch(/^aether-library-backup-\d{4}-\d\d-\d\d\.json$/);
  expect(mimeType).toBe('application/json');
  const backup = JSON.parse(Buffer.from(base64, 'base64').toString('utf8'));
  expect(backup).toMatchObject({ format: 'aether-backup-v1', likes: [track], playlists: [playlist] });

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
  expect(downloads).toEqual(['blob:backup aether-library-backup-0000-00-00.json']);
});
