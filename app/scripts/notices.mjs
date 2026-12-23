// Collects the licences of everything that ends up in the installer.
// Usage: node app/scripts/notices.mjs <output file>
import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const app = join(root, 'app');
const output = process.argv[2];
if (!output) {
  console.error('usage: node app/scripts/notices.mjs <output file>');
  process.exit(1);
}

const LICENCE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense|ofl)/i;

/** The licence texts in a folder, by file name. */
function texts(folder) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENCE_FILE.test(entry.name))
    .map((entry) => readFileSync(join(folder, entry.name), 'utf8').replaceAll('\r\n', '\n').trim())
    .filter((text) => text.length > 0);
}

/** The Rust packages that are linked into the program on Windows. */
function crates() {
  const metadata = JSON.parse(
    execFileSync(
      'cargo',
      ['metadata', '--format-version=1', '--locked', '--filter-platform=x86_64-pc-windows-msvc'],
      { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }
    )
  );
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const own = new Set(metadata.workspace_members);
  const start = metadata.packages.find((p) => p.name === 'pastal-app').id;
  const seen = new Set([start]);
  for (const id of seen) {
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some((kind) => kind.kind === null)) seen.add(dep.pkg);
    }
  }
  return metadata.packages
    .filter((p) => seen.has(p.id) && !own.has(p.id))
    .map((p) => ({
      name: p.name,
      version: p.version,
      licence: p.license ?? 'see the text',
      source: p.repository ?? `https://crates.io/crates/${p.name}`,
      texts: texts(dirname(p.manifest_path))
    }));
}

/** The packages whose code or files are part of the web interface. */
function scripts() {
  const bundled = ['svelte', '@sveltejs/kit', '@inlang/paraglide-js', 'tailwindcss'];
  const { dependencies } = JSON.parse(readFileSync(join(app, 'package.json'), 'utf8'));
  return [...Object.keys(dependencies), ...bundled].map((name) => {
    const folder = join(app, 'node_modules', name);
    const manifest = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'));
    const repository = manifest.repository?.url ?? manifest.repository;
    return {
      name,
      version: manifest.version,
      licence: manifest.license ?? 'see the text',
      source: repository ?? `https://www.npmjs.com/package/${name}`,
      texts: texts(folder)
    };
  });
}

const fonts = {
  name: 'Sofia Sans (TrueType)',
  version: '',
  licence: 'OFL-1.1',
  source: 'https://github.com/lettersoup/Sofia-Sans',
  texts: texts(join(root, 'crates/pastal-io/assets'))
};

const packages = [...crates(), ...scripts(), fonts].sort((a, b) => (a.name < b.name ? -1 : 1));
const byText = new Map();
for (const item of packages) {
  for (const text of item.texts) {
    byText.set(text, [...(byText.get(text) ?? []), `${item.name} ${item.version}`.trim()]);
  }
}

const line = '='.repeat(78);
const list = packages.map(
  (p) => `${p.name} ${p.version}\n  Licence: ${p.licence}\n  Source:  ${p.source}`
);
const all = [...byText].map(([text, users]) => `${line}\nUsed by: ${users.join(', ')}\n\n${text}`);
const file = [
  'PASTAL contains the following software of other authors. None of it was changed.',
  'The source code of every package is available at the address next to it. This',
  'includes the packages under the Mozilla Public License 2.0.',
  '',
  ...list,
  '',
  ...all,
  ''
].join('\n');

mkdirSync(dirname(resolve(output)), { recursive: true });
writeFileSync(output, file);
const without = packages.filter((p) => p.texts.length === 0).map((p) => p.name);
console.log(`${packages.length} packages, ${byText.size} different texts`);
if (without.length > 0) console.log(`named without a text of their own: ${without.join(', ')}`);
