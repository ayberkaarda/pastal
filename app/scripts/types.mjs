// Generates the TypeScript types from Rust. Without --write it only compares
// them with the committed files and fails on a difference.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const committed = join(root, 'app', 'src', 'lib', 'bindings');
const generated = mkdtempSync(join(tmpdir(), 'pastal-types-'));

function read(directory) {
  const files = readdirSync(directory, { recursive: true }).filter((name) => name.endsWith('.ts'));
  return new Map(
    files.sort().map((name) => [name, readFileSync(join(directory, name), 'utf8').replaceAll('\r\n', '\n')])
  );
}

try {
  execFileSync('cargo', ['test', '--workspace', '--locked', '--quiet', 'export_bindings'], {
    cwd: root,
    env: { ...process.env, TS_RS_EXPORT_DIR: generated },
    stdio: ['ignore', 'ignore', 'inherit']
  });
  const expected = read(generated);
  if (expected.size === 0) throw new Error('no types were generated');

  if (process.argv.includes('--write')) {
    rmSync(committed, { recursive: true, force: true });
    cpSync(generated, committed, { recursive: true });
    console.log(`wrote ${expected.size} type file(s)`);
  } else {
    const actual = read(committed);
    const stale = [...new Set([...expected.keys(), ...actual.keys()])].filter(
      (name) => expected.get(name) !== actual.get(name)
    );
    if (stale.length > 0) {
      console.error(`stale types: ${stale.join(', ')}. Run "just types".`);
      process.exitCode = 1;
    } else {
      console.log(`${expected.size} type file(s) up to date`);
    }
  }
} finally {
  rmSync(generated, { recursive: true, force: true });
}
