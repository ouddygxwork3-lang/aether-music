import { afterEach, expect, test, vi } from 'vitest';
import { PlayerProvider } from '../store/PlayerContext';
import { cleanUpApp, container, renderApp } from '../test/androidApp';
import { ReplayPage } from './ReplayPage';

vi.mock('../audio/engine', () => ({
  audioEngine: new Proxy({}, { get: () => vi.fn(async () => undefined) }),
}));

afterEach(cleanUpApp);

const replay = (topHour?: number) => ({
  '/api/library/replay': {
    period: 'all',
    totalPlays: 1,
    totalListeningMs: 60_000,
    uniqueTracks: 1,
    uniqueArtists: 1,
    streakDays: 1,
    topHour,
    topTracks: [],
    topArtists: [],
    recentMonths: [],
  },
});

const open = (topHour?: number) =>
  renderApp(
    <PlayerProvider>
      <ReplayPage />
    </PlayerProvider>,
    replay(topHour)
  );

test('the favourite hour is shown in the listener\'s own time zone', async () => {
  const timeZone = process.env.TZ;
  process.env.TZ = 'Asia/Bangkok';
  try {
    await open(13); // UTC
    expect(container.textContent).toContain('Most active around 8:00 PM');
  } finally {
    process.env.TZ = timeZone;
  }
});

test('without a favourite hour, nothing is said about it', async () => {
  await open();
  expect(container.textContent).not.toContain('Most active');
});
