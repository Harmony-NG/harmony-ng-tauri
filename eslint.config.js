import js from '@eslint/js';
import { defineConfig } from 'eslint/config';
import globals from 'globals';
import ts from 'typescript-eslint';

export default defineConfig(
  { ignores: ['.core/', 'dist/', 'src-tauri/'] },
  js.configs.recommended,
  ts.configs.recommended,
  { files: ['src/**'], languageOptions: { globals: globals.browser } },
  { files: ['scripts/**', 'tests/**'], languageOptions: { globals: globals.node } },
);
