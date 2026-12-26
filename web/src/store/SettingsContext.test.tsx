import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { cleanUpApp, renderApp } from '../test/androidApp';
import { useSettings } from './SettingsContext';

afterEach(cleanUpApp);

test('the limiter switch is read from and saved to the server', async () => {
  const saved: unknown[] = [];
  let app!: ReturnType<typeof useSettings>;
  const Probe = () => {
    app = useSettings();
    return null;
  };
  await renderApp(<Probe />, {
    '/api/settings': (init?: RequestInit) => {
      if (init?.method === 'PUT') saved.push(JSON.parse(init.body as string));
      return Response.json({ language: 'en', eqLimiterEnabled: false });
    },
  });
  expect(app.limiterEnabled).toBe(false);

  await act(async () => app.setLimiterEnabled(true));
  expect(app.limiterEnabled).toBe(true);
  await vi.waitFor(() => expect(saved).toEqual([{ eqLimiterEnabled: true }]));
});
