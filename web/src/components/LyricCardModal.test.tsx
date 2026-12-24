import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { cleanUpApp, clickButton, renderApp, stubAndroidApp, toasts } from '../test/androidApp';
import type { LyricLine, SwirlPalette, Track } from '../types/api';
import { LyricCardModal } from './LyricCardModal';

afterEach(cleanUpApp);

const track = { videoId: 'abc123', title: 'Song', artist: 'ศิลปิน', thumbnailUrl: null } as Track;
const lines = [{ text: 'first line', isGap: false }] as LyricLine[];
const palette = { swirlColors: ['#111111', '#222222', '#333333', '#444444'] } as unknown as SwirlPalette;

test('in the app, the lyric card says it is saved only once the app has written it', async () => {
  // jsdom has no canvas: skip the drawing and hand back a fixed picture.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  vi.spyOn(HTMLCanvasElement.prototype, 'toBlob').mockImplementation((done, type) =>
    done(new Blob(['picture'], { type }))
  );
  const saveFile = stubAndroidApp();
  await renderApp(
    <LyricCardModal open onClose={() => {}} track={track} lines={lines} palette={palette} initialLineIndex={0} />
  );
  await clickButton('Download PNG');
  await vi.waitFor(() => expect(saveFile).toHaveBeenCalledOnce());
  const [requestId, ...file] = saveFile.mock.calls[0];
  expect(file).toEqual(['Rinoto-Lyrics-ศิลปิน-Song.png', 'image/png', 'cGljdHVyZQ==']);
  expect(toasts()).toEqual([]);

  await act(async () => window.__aetherFileSaveResult?.({ requestId, status: 'saved' }));
  expect(toasts()).toEqual(['File saved']);
});
