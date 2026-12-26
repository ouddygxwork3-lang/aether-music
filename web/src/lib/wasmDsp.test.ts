// @vitest-environment node
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';
import { EQ_PRESET_MAP } from './wasmDsp';

test('the EQ presets match the Rust ones, which the app uses once WASM is loaded', () => {
  const rust = readFileSync(resolve(process.cwd(), '../crates/aether-dsp/src/equalizer.rs'), 'utf8');
  const presets = [...rust.matchAll(/id: "(\w+)",\s*name: "[^"]*",\s*gains: \[([^\]]+)\]/g)].map(
    ([, id, gains]) => [id, gains.split(',').map(Number)] as const
  );
  expect(presets).toHaveLength(17);
  const web = Object.fromEntries(Object.entries(EQ_PRESET_MAP).map(([id, p]) => [id, p.bands]));
  expect(web).toEqual(Object.fromEntries(presets));
});
