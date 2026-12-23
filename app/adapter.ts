import adapterStatic from '@sveltejs/adapter-static';
import type { Adapter } from '@sveltejs/kit';
import { readFileSync, writeFileSync } from 'node:fs';

const PAGE = 'build/index.html';
const START = 'build/start.js';

/**
 * Writes the static build and moves the script that starts the page into a
 * file, so that the page has no inline script.
 */
export default function adapter(): Adapter {
  const base = adapterStatic({ strict: true });
  return {
    ...base,
    name: 'pastal-static',
    async adapt(builder) {
      await base.adapt(builder);
      const page = readFileSync(PAGE, 'utf8');
      const scripts = [...page.matchAll(/<script>([\s\S]*?)<\/script>/g)];
      const [script] = scripts;
      if (scripts.length !== 1 || script?.[1] === undefined) {
        throw new Error(`expected one inline script, found ${scripts.length}`);
      }
      writeFileSync(START, script[1]);
      writeFileSync(PAGE, page.replace(script[0], '<script src="./start.js"></script>'));
    }
  };
}
