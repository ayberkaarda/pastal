// Fetches the benchmark instances and compares the solver with sparrow.
//
//   node benches/bench.mjs fetch
//   node benches/bench.mjs run --sparrow <path to its binary> [--seconds 10] [--seeds 5] [--only swim,shirts]
//
// Runs one program at a time, so that they do not take processor time from each other.
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { cpus, tmpdir, totalmem } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const COMMIT = '07f8bf53dc4d517f2b7c18a07047365e80a2c0d9';
const SOURCE = `https://raw.githubusercontent.com/JeroenGar/sparrow/${COMMIT}/data/input`;
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const folder = join(root, 'benches', 'instances');
const checksums = JSON.parse(readFileSync(join(root, 'benches', 'instances.json'), 'utf8'));

async function fetchInstances() {
	mkdirSync(folder, { recursive: true });
	for (const [name, expected] of Object.entries(checksums)) {
		const response = await fetch(`${SOURCE}/${name}.json`);
		if (!response.ok) throw new Error(`${name}: HTTP ${response.status}`);
		const bytes = Buffer.from(await response.arrayBuffer());
		const actual = createHash('sha256').update(bytes).digest('hex');
		if (actual !== expected) throw new Error(`${name}: checksum ${actual}, expected ${expected}`);
		writeFileSync(join(folder, `${name}.json`), bytes);
		console.log(`${name}: ok`);
	}
}

const median = (values) => {
	const sorted = [...values].sort((a, b) => a - b);
	const middle = sorted.length >> 1;
	return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
};

function ours(binary, file, seconds, seed, threads) {
	const output = execFileSync(
		binary,
		['nest', file, '--seconds', seconds, '--seed', seed, '--restarts', threads],
		{ encoding: 'utf8', env: { ...process.env, RAYON_NUM_THREADS: threads } }
	);
	const [, length] = /length ([\d.]+)/.exec(output) ?? [];
	if (!length) throw new Error(`unexpected output: ${output}`);
	return Number(length);
}

function sparrow(binary, file, seconds, seed, scratch) {
	const run = spawnSync(binary, ['-i', file, '-t', seconds, '-s', seed], {
		cwd: scratch,
		encoding: 'utf8'
	});
	if (run.status !== 0) throw new Error(`sparrow failed: ${run.stderr}`);
	const { name } = JSON.parse(readFileSync(file, 'utf8'));
	const result = JSON.parse(readFileSync(join(scratch, 'output', `final_${name}.json`), 'utf8'));
	return result.solution.strip_width;
}

function run(options) {
	if (!options.sparrow) throw new Error('--sparrow is missing');
	const theirs = resolve(options.sparrow);
	const seconds = String(options.seconds ?? 10);
	const seeds = Array.from({ length: Number(options.seeds ?? 5) }, (_, i) => String(i + 1));
	const names = options.only?.split(',') ?? Object.keys(checksums);
	const binary = join(root, 'target', 'release', process.platform === 'win32' ? 'pastal-cli.exe' : 'pastal-cli');
	const all = String(cpus().length);
	const scratch = mkdtempSync(join(tmpdir(), 'pastal-bench-'));
	console.log(`${cpus()[0].model.trim()}, ${all} threads, ${Math.round(totalmem() / 2 ** 30)} GB`);
	console.log(`${seconds} s per run, seeds 1 to ${seeds.length}, median length\n`);
	console.log(`| Instance | sparrow | PASTAL, 3 threads | difference | PASTAL, ${all} threads | difference |`);
	console.log('|---|---:|---:|---:|---:|---:|');
	const raw = {};
	for (const name of names) {
		const file = join(folder, `${name}.json`);
		if (!existsSync(file)) throw new Error(`${name} is missing, run "fetch" first`);
		raw[name] = {
			sparrow: seeds.map((s) => sparrow(theirs, file, seconds, s, scratch)),
			three: seeds.map((s) => ours(binary, file, seconds, s, '3')),
			all: seeds.map((s) => ours(binary, file, seconds, s, all))
		};
		const base = median(raw[name].sparrow);
		const cells = [raw[name].three, raw[name].all].map((lengths) => {
			const length = median(lengths);
			const difference = (length / base - 1) * 100;
			return `${length.toFixed(2)} | ${difference > 0 ? '+' : ''}${difference.toFixed(2)} %`;
		});
		console.log(`| ${name} | ${base.toFixed(2)} | ${cells.join(' | ')} |`);
	}
	writeFileSync(join(root, 'target', 'bench.json'), JSON.stringify(raw, null, '\t'));
}

const [command, ...rest] = process.argv.slice(2);
const options = {};
for (let i = 0; i < rest.length; i += 2) options[rest[i].replace(/^--/, '')] = rest[i + 1];
if (command === 'fetch') await fetchInstances();
else if (command === 'run') run(options);
else {
	console.error('usage: node benches/bench.mjs fetch | run --sparrow <binary> [--seconds n] [--seeds n] [--only a,b]');
	process.exitCode = 2;
}
