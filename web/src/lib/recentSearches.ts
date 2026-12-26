import { api } from '../api/client';
import { getRemoteServerUrl, isAndroidNative } from '../bridge/android';

const KEY = 'aether.recent_searches.v1';

/**
 * The app's own server gets a new port, and with it an empty `localStorage`, at every launch, so
 * there the server keeps the list. Several people can share any other server: it must not.
 */
const serverKeepsThem = () => isAndroidNative() && !getRemoteServerUrl();

export function cachedRecentSearches(): string[] {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? (JSON.parse(raw) as string[]) : [];
  } catch {
    return [];
  }
}

export async function loadRecentSearches(): Promise<string[]> {
  const cached = cachedRecentSearches();
  if (cached.length > 0 || !serverKeepsThem()) return cached;
  try {
    return (await api.getState<string[]>('recent_searches')).value ?? [];
  } catch {
    return [];
  }
}

export function saveRecentSearches(searches: string[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify(searches));
  } catch {
    // ignore
  }
  if (serverKeepsThem()) void api.putState('recent_searches', searches).catch(() => undefined);
}
