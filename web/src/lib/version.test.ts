/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';
import { APP_VERSION, versionCodeOf } from './version';

test('app version comes from Cargo.toml', () => {
  const cargoToml = readFileSync(resolve(process.cwd(), '../Cargo.toml'), 'utf8');
  expect(cargoToml).toContain(`\nversion = "${APP_VERSION}"\n`);
});

test('version code matches the Android formula', () => {
  expect(versionCodeOf('1.0.1')).toBe(10001);
  expect(versionCodeOf('2.13.4')).toBe(21304);
});
