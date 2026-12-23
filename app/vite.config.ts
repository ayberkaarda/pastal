import { paraglideVitePlugin } from '@inlang/paraglide-js';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';
import adapter from './adapter.ts';

/**
 * The route announcer of SvelteKit has an inline style, which the content
 * security policy blocks. The same rules are in app.css.
 */
const announcer: Plugin = {
  name: 'announcer-without-inline-style',
  enforce: 'pre',
  transform: {
    filter: { code: 'svelte-announcer' },
    handler: (code) => code.replace(/(id="svelte-announcer"[^>]*?)\sstyle="[^"]*"/, '$1')
  }
};

export default defineConfig({
  plugins: [
    announcer,
    paraglideVitePlugin({
      project: './project.inlang',
      outdir: './src/lib/paraglide',
      strategy: ['localStorage', 'baseLocale']
    }),
    tailwindcss(),
    sveltekit({ adapter: adapter() })
  ],
  // The content security policy allows files of the app, not data: URLs.
  build: { assetsInlineLimit: 0 },
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  test: { include: ['src/**/*.test.ts'] }
});
