// Starts the built app with a hidden window and reports whether it rendered.
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const name = process.platform === 'win32' ? 'pastal-app.exe' : 'pastal-app';
const result = spawnSync(join(root, 'target', 'debug', name), ['--smoke-test'], {
  stdio: 'inherit',
  timeout: 60_000,
  windowsHide: true
});
if (result.error) console.error(result.error.message);
process.exitCode = result.status ?? 1;
