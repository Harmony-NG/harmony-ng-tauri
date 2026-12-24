import { defineConfig } from 'vitest/config';

// One classic script: the app runs it in the webview before any script of the page (src-tauri/src/lib.rs).
export default defineConfig({
  build: {
    target: ['chrome111', 'safari16.4'],
    lib: {
      entry: 'src/main.ts',
      formats: ['iife'],
      name: 'harmonyBridge',
      fileName: () => 'bridge.js',
    },
  },
  test: {
    environment: 'jsdom',
    setupFiles: 'tests/layout.ts',
    include: ['src/**/*.test.ts', 'tests/**/*.test.ts'],
  },
});
