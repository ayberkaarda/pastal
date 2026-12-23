// Serves the web build for the browser tests under the content security policy
// of the app, and passes `/bridge/...` on to the real commands.
import { createServer, request as send } from 'node:http';
import { readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const app = join(dirname(fileURLToPath(import.meta.url)), '..');
const build = join(app, 'build');
const port = Number(process.argv[2] ?? 4173);
const BRIDGE = { host: '127.0.0.1', port: 4174 };
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.txt': 'text/plain; charset=utf-8',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2'
};

const config = JSON.parse(readFileSync(join(app, 'src-tauri', 'tauri.conf.json'), 'utf8'));
// The app talks to Rust without the network. Here the commands need this server.
const policy = { ...config.app.security.csp, 'connect-src': "'self'" };
const csp = Object.entries(policy)
  .map(([directive, sources]) => `${directive} ${sources}`)
  .join('; ');

function passOn(request, response, path) {
  const { method, headers } = request;
  const forward = send({ ...BRIDGE, path, method, headers }, (answer) => {
    response.writeHead(answer.statusCode ?? 502, { 'Content-Type': 'application/json' });
    answer.pipe(response);
  });
  forward.on('error', () => response.destroy());
  response.on('close', () => forward.destroy());
  request.pipe(forward);
}

createServer((request, response) => {
  const { pathname } = new URL(request.url ?? '/', 'http://localhost');
  if (pathname.startsWith('/bridge/')) {
    passOn(request, response, pathname.slice('/bridge'.length));
    return;
  }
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
}).listen(port, 'localhost');
