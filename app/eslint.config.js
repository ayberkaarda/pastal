import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import { defineConfig, globalIgnores } from 'eslint/config';
import ts from 'typescript-eslint';

export default defineConfig(
  globalIgnores(['.svelte-kit/', 'build/', 'test-results/', 'playwright-report/', 'src/lib/paraglide/', 'src/lib/bindings/', 'src-tauri/']),
  js.configs.recommended,
  ts.configs.strict,
  svelte.configs.recommended,
  { rules: { 'no-undef': 'off' } },
  {
    files: ['**/*.svelte', '**/*.svelte.ts'],
    languageOptions: { parserOptions: { parser: ts.parser } }
  }
);
