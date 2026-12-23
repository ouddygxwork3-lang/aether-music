import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MemoryRouter } from 'react-router-dom';
import { vi } from 'vitest';
import { ToastContainer } from '../components/ToastContainer';
import { LibraryProvider } from '../store/LibraryContext';
import { SettingsProvider } from '../store/SettingsContext';

let root: Root | null = null;
export let container: HTMLElement;

type Handler = (init?: RequestInit) => Response;

/**
 * Renders inside the real providers, in English. `responses` stands in for the server: the JSON to
 * answer with for each path, or a function that builds the answer.
 */
export async function renderApp(ui: ReactNode, responses: Record<string, unknown> = {}) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  vi.stubGlobal('fetch', vi.fn(async (url: string, init?: RequestInit) => {
    const body = responses[url.split('?')[0]];
    const answer =
      typeof body === 'function'
        ? (body as Handler)(init)
        : Response.json(body ?? {}, { status: body ? 200 : 404 });
    // Node's Response makes Node Blobs, which jsdom's FileReader refuses. A browser has one Blob.
    answer.blob = async () =>
      new Blob([await answer.arrayBuffer()], { type: answer.headers.get('content-type') ?? '' });
    return answer;
  }));
  localStorage.setItem('aether.settings.v1', JSON.stringify({ language: 'en' }));
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  await act(async () =>
    root!.render(
      <MemoryRouter>
        <SettingsProvider>
          <LibraryProvider>
            {ui}
            <ToastContainer />
          </LibraryProvider>
        </SettingsProvider>
      </MemoryRouter>
    )
  );
}

export async function cleanUpApp() {
  await act(async () => root?.unmount());
  root = null;
  container.remove();
  localStorage.clear();
  delete window.AetherNative;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
}

export async function clickButton(label: string) {
  const button = [...container.querySelectorAll('button')].find((b) => b.textContent === label)!;
  await act(async () => button.click());
}

export const toasts = () =>
  [...container.querySelectorAll('.fixed.top-4 span')].map((el) => el.textContent);

/** Stands in for the Kotlin side: accepts every save and leaves the answer to the test. */
export function stubAndroidApp() {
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
