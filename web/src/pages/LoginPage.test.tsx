import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, test, vi } from 'vitest';
import { SettingsProvider } from '../store/SettingsContext';
import { LoginPage } from './LoginPage';

afterEach(() => {
  vi.unstubAllGlobals();
  delete window.AetherNative;
});

// The redirect to /login unloads the player, so nothing else can report that the music stopped.
test('opening the login page tells the Android service that playback stopped', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('fetch', vi.fn(async () => new Response('{}', { status: 401 })));
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const updatePlaybackState = vi.fn();
  const setTransitioning = vi.fn();
  window.AetherNative = {
    updatePlaybackState,
    setTransitioning,
    getRemoteServerUrl: () => 'https://music.example.com',
  } as unknown as typeof window.AetherNative;
  window.history.pushState(null, '', '/login');

  const root = createRoot(document.createElement('div'));
  await act(async () => root.render(<SettingsProvider><LoginPage /></SettingsProvider>));

  expect(setTransitioning).toHaveBeenLastCalledWith(false);
  expect(updatePlaybackState).toHaveBeenLastCalledWith(false, 0, 0, 1);
  await act(async () => root.unmount());
});
