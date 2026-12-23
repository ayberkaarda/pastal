// Serves the web build for the browser tests under the content security policy
// of the app. Only the connection to the bridge is added.
import { createServer } from 'node:http';
import { readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = join(dirname(fileURLToPath(import.meta.url)), '..');
const build = join(app, 'build');
const BRIDGE = 'http://127.0.0.1:4174';
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
  '.txt': 'text/plain; charset=utf-8',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2'
};

const config = JSON.parse(readFileSync(join(app, 'src-tauri', 'tauri.conf.json'), 'utf8'));
const policy = { ...config.app.security.csp, 'connect-src': BRIDGE };
const csp = Object.entries(policy)
  .map(([directive, sources]) => `${directive} ${sources}`)
  .join('; ');

createServer((request, response) => {
  const { pathname } = new URL(request.url ?? '/', 'http://localhost');
  const path = normalize(join(build, pathname === '/' ? 'index.html' : decodeURIComponent(pathname)));
  try {
    if (!path.startsWith(build + sep) || !statSync(path).isFile()) throw new Error('not found');
    response.writeHead(200, {
      'Content-Type': TYPES[extname(path)] ?? 'application/octet-stream',
      'Content-Security-Policy': csp
    });
    response.end(readFileSync(path));
  } catch {
    response.writeHead(404).end();
  }
}).listen(4173, 'localhost');
