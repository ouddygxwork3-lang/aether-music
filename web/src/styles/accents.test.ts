/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, expect, test } from 'vitest';
import { ACCENT_PRESETS } from '../store/SettingsContext';

const root = document.documentElement;
const token = (name: string) => getComputedStyle(root).getPropertyValue(name).trim();

beforeAll(() => {
  const style = document.createElement('style');
  const css = readFileSync(resolve(process.cwd(), 'src/styles/index.css'), 'utf8');
  style.textContent = css.replace(/^@import .*$/gm, '');
  document.head.append(style);
});

/** WCAG 2 contrast ratio of two #rrggbb colors. */
function contrast(a: string, b: string): number {
  const luminance = (hex: string) => {
    const [red, green, blue] = [1, 3, 5].map((i) => {
      const channel = parseInt(hex.slice(i, i + 2), 16) / 255;
      return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  };
  const [dark, light] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (light + 0.05) / (dark + 0.05);
}

test.each(ACCENT_PRESETS.flatMap(({ key }) => [[key, 'dark'], [key, 'light']]))(
  'button text stands out on the %s accent in the %s theme',
  (accent, theme) => {
    root.dataset.accent = accent;
    root.dataset.theme = theme;
    expect(contrast(token('--on-accent'), token('--accent'))).toBeGreaterThanOrEqual(3);
  }
);
