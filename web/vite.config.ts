/// <reference types="vitest/config" />
import { readFileSync } from 'node:fs';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

// Cargo.toml holds the only copy of the app version.
const appVersion = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8').match(
  /^version\s*=\s*"(\d+\.\d+\.\d+)"/m
)?.[1];
if (!appVersion) throw new Error('No workspace version found in ../Cargo.toml');

export default defineConfig({
  define: { __APP_VERSION__: JSON.stringify(appVersion) },
  plugins: [react(), tailwindcss()],
  server: {
    host: '127.0.0.1',
    port: 5173,
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8787',
        changeOrigin: true,
      },
    },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2022',
    sourcemap: false,
    rollupOptions: {
      output: {
        manualChunks: {
          vendor: ['react', 'react-dom', 'react-router-dom'],
          icons: ['lucide-react'],
        },
      },
    },
  },
  test: {
    environment: 'jsdom',
  },
  optimizeDeps: {
    exclude: ['aether_wasm'],
  },
});
