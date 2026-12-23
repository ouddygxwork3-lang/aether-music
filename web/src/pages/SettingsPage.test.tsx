// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { ToastContainer } from '../components/ToastContainer';
import { LibraryProvider } from '../store/LibraryContext';
import { SettingsProvider } from '../store/SettingsContext';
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

let root: Root;
let container: HTMLElement;

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  vi.stubGlobal('fetch', vi.fn(async (url: string) => {
    const body = responses[url.split('?')[0]];
    return body ? Response.json(body) : new Response('{}', { status: 404 });
  }));
  localStorage.setItem('aether.settings.v1', JSON.stringify({ language: 'en' }));
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  localStorage.clear();
  delete window.AetherNative;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function openSettings() {
  await act(async () =>
    root.render(
      <MemoryRouter>
        <SettingsProvider>
          <LibraryProvider>
            <SettingsPage />
            <ToastContainer />
          </LibraryProvider>
        </SettingsProvider>
      </MemoryRouter>
    )
  );
}

async function clickExport() {
  const button = [...container.querySelectorAll('button')].find(
    (b) => b.textContent === 'Export Full Backup JSON'
  )!;
  await act(async () => button.click());
}

const toasts = () => [...container.querySelectorAll('.fixed.top-4 span')].map((el) => el.textContent);

function stubNative() {
  const saveFile = vi.fn((_id: string, _name: string, _mime: string, _base64: string) => true);
  window.AetherNative = {
    saveFile,
    getServerBaseUrl: () => '',
    getRemoteServerUrl: () => '',
    getAppInfo: () => '{}',
    setSystemBarStyle() {},
  } as unknown as typeof window.AetherNative;
  return saveFile;
}

test.each([
  ['saved', 'File saved'],
  ['cancelled', 'File not saved'],
  ['failed', 'Could not save the file'],
] as const)('in the app, "%s" is what decides the message', async (status, message) => {
  const saveFile = stubNative();
  await openSettings();
  await clickExport();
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
  await openSettings();
  await clickExport();
  await vi.waitFor(() => expect(toasts()).toEqual(['Export Full Backup JSON']));
  expect(downloads).toEqual(['blob:backup aether-library-backup-0000-00-00.json']);
});
