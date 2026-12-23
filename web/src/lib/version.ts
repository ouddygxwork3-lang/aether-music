// Injected by vite.config.ts from the workspace version in Cargo.toml.
declare const __APP_VERSION__: string;

export const APP_VERSION: string = __APP_VERSION__;

/** Same formula as `android/app/build.gradle.kts` and `routes/system.rs`. */
export function versionCodeOf(version: string): number {
  const [major, minor, patch] = version.split('.').map(Number);
  return major * 10_000 + minor * 100 + patch;
}
