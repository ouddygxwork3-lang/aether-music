import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { ArtworkImage } from './ArtworkImage';

let root: Root;
let container: HTMLElement;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
});

afterEach(async () => {
  await act(async () => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

const show = (src: string) => act(async () => root.render(<ArtworkImage src={src} alt="" />));
const image = () => container.querySelector('img');

test('a cover that failed to load does not hide the next song\'s cover', async () => {
  await show('/api/local/a/art');
  await act(async () => image()!.dispatchEvent(new Event('error')));
  expect(image()).toBeNull();

  await show('/api/local/b/art');
  expect(image()?.getAttribute('src')).toBe('/api/local/b/art');
});

test('each cover fades in by itself', async () => {
  await show('/api/local/a/art');
  await act(async () => image()!.dispatchEvent(new Event('load')));
  expect(image()!.className).toContain('opacity-100');

  await show('/api/local/b/art');
  expect(image()!.className).toContain('opacity-0');
});
