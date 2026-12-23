import { afterEach, expect, test, vi } from 'vitest';
import { api, needsLogin } from './client';

afterEach(() => vi.unstubAllGlobals());

test('401 sends the user to the login page except where login is not needed', () => {
  expect(needsLogin(401, '/')).toBe(true);
  expect(needsLogin(401, '/library')).toBe(true);
  expect(needsLogin(401, '/login')).toBe(false);
  expect(needsLogin(401, '/download')).toBe(false);
  expect(needsLogin(403, '/')).toBe(false);
});

test('login posts the password as JSON', async () => {
  const fetchMock = vi.fn(async () => new Response('{"ok":true}', { status: 200 }));
  vi.stubGlobal('fetch', fetchMock);
  await api.login('รหัสลับ');
  const [url, init] = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
  expect(url).toBe('/api/auth/login');
  expect(init.method).toBe('POST');
  expect(init.body).toBe('{"password":"รหัสลับ"}');
});
