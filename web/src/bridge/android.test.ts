// @vitest-environment jsdom
import { afterEach, expect, test, vi } from 'vitest';
import { saveNativeFile } from './android';

type SaveFile = NonNullable<NonNullable<typeof window.AetherNative>['saveFile']>;

function stubNative(saveFile?: SaveFile) {
  window.AetherNative = { saveFile } as unknown as typeof window.AetherNative;
}

afterEach(() => {
  delete window.AetherNative;
});

test('sends the name, type and UTF-8 bytes to the app and waits for its answer', async () => {
  const saveFile = vi.fn<SaveFile>(() => true);
  stubNative(saveFile);

  let settled = false;
  const result = saveNativeFile(new Blob(['{"เพลง":"é"}'], { type: 'application/json' }), 'backup.json');
  void result.then(() => (settled = true));
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());

  const [requestId, fileName, mimeType, base64] = saveFile.mock.calls[0];
  expect(fileName).toBe('backup.json');
  expect(mimeType).toBe('application/json');
  expect(base64).toBe('eyLguYDguJ7guKXguIciOiLDqSJ9');

  await new Promise((r) => setTimeout(r, 0));
  expect(settled).toBe(false);

  window.__aetherFileSaveResult?.({ requestId, status: 'saved' });
  expect(await result).toBe('saved');
});

test('an answer to another request does not settle this one', async () => {
  const saveFile = vi.fn<SaveFile>(() => true);
  stubNative(saveFile);

  const first = saveNativeFile(new Blob(['1']), 'a.txt');
  const second = saveNativeFile(new Blob(['2']), 'b.txt');
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledTimes(2));
  const idOf = (name: string) => saveFile.mock.calls.find((call) => call[1] === name)![0];

  window.__aetherFileSaveResult?.({ requestId: idOf('b.txt'), status: 'failed' });
  window.__aetherFileSaveResult?.({ requestId: idOf('a.txt'), status: 'cancelled' });
  expect(await first).toBe('cancelled');
  expect(await second).toBe('failed');
});

test('a status this page does not know counts as a failure', async () => {
  const saveFile = vi.fn<SaveFile>(() => true);
  stubNative(saveFile);
  const result = saveNativeFile(new Blob(['x']), 'x.txt');
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());
  window.__aetherFileSaveResult?.({ requestId: saveFile.mock.calls[0][0], status: 'queued' as 'saved' });
  expect(await result).toBe('failed');
});

test.each<[string, SaveFile | undefined]>([
  ['refuses the call', () => false],
  ['throws', () => { throw new Error('Java exception'); }],
  ['is too old to have saveFile', undefined],
])('fails when the app %s', async (_name, saveFile) => {
  stubNative(saveFile);
  expect(await saveNativeFile(new Blob(['x']), 'x.txt')).toBe('failed');
});
