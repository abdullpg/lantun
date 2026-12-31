#!/usr/bin/env node
/**
 * code-sync.mjs v3: packs the repo's source into text a reviewer (person or model) can read.
 *
 *   node ui/code-sync.mjs [--include <path>]... [--exclude <path>]... [--since <commit>] [--split <KB>]
 *                         [--out <file>] [--all]
 *
 * Read-only: it writes nothing but its own output, and takes no patches back. Only files git tracks
 * are packed, so .env, CLAUDE.md, catatan/ and other local files cannot leak. Paths are relative to
 * the repo root. Lock files, translations, test fixtures, generated graphs, old specs, SVGs and the licence are left
 * out unless --all.
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const git = (cwd, ...args) =>
	execFileSync('git', args, { cwd, encoding: 'utf8', maxBuffer: 64 << 20 });
const NOISE = /(^|\/)(Cargo\.lock|pnpm-lock\.yaml|package-lock\.json|LICENSE)$|(^|\/)(locales|fixtures)\/|^(graphify-out|docs\/superpowers)\/|\.svg$/;

function die(message) {
	console.error(`ERROR: ${message}`);
	process.exit(1);
}

const tidyPath = (p) => p.replace(/\\/g, '/').replace(/^(\.\/)+/, '').replace(/\/+$/, '');
const under = (file, prefix) => file === prefix || file.startsWith(`${prefix}/`);

function options(argv) {
	const opts = { include: [], exclude: [], split: 0, out: 'catatan/audit/lantun-src.txt', all: false };
	for (let i = 0; i < argv.length; i++) {
		const name = argv[i];
		if (name === '--all') {
			opts.all = true;
			continue;
		}
		if (!['--include', '--exclude', '--since', '--split', '--out'].includes(name)) die(`unknown option ${name}`);
		const value = argv[++i];
		if (!value || value.startsWith('--')) die(`${name} needs a value`);
		if (name === '--include' || name === '--exclude') opts[name.slice(2)].push(tidyPath(value));
		else if (name === '--out') opts.out = value;
		else if (name === '--since') opts.since = value;
		else if (Number(value) > 0) opts.split = Number(value) * 1024;
		else die('--split needs a size in KB');
	}
	return opts;
}

/** The text of a file, or null for a binary one. */
function text(buffer) {
	const utf16 = buffer[0] === 0xff && buffer[1] === 0xfe; // PowerShell's default
	const decoded = buffer.toString(utf16 ? 'utf16le' : 'utf8').replace(/^\uFEFF/, '');
	return decoded.includes('\0') ? null : decoded.replace(/\r\n?/g, '\n');
}

function block(file, content) {
	const lines = content.replace(/\n$/, '').split('\n');
	const width = String(lines.length).length;
	const body = lines.map((line, i) => `${String(i + 1).padStart(width)}| ${line}`).join('\n');
	return { file, lines: lines.length, body: `=== FILE: ${file} ===\n${body}\n\n` };
}

const opts = options(process.argv.slice(2));
const root = path.resolve(git(HERE, 'rev-parse', '--show-toplevel').trim());
const tracked = git(root, 'ls-files', '-z').split('\0').filter(Boolean);

for (const wanted of opts.include) {
	if (!tracked.some((file) => under(file, wanted))) die(`--include ${wanted}: nothing tracked there`);
}
const out = path.resolve(root, opts.out);
if (tracked.includes(tidyPath(path.relative(root, out)))) die('--out would overwrite a tracked file');

// --since: only what changed after that commit or branch.
const changed =
	opts.since && new Set(git(root, 'diff', '--name-only', '-z', opts.since, '--').split('\0'));

const blocks = [];
let binary = 0;
for (const file of tracked) {
	if (changed && !changed.has(file)) continue;
	if (opts.include.length && !opts.include.some((p) => under(file, p))) continue;
	if (opts.exclude.some((p) => under(file, p))) continue;
	if (!opts.all && NOISE.test(file)) continue;
	const absolute = path.join(root, file);
	if (!fs.existsSync(absolute) || !fs.lstatSync(absolute).isFile()) continue;
	const content = text(fs.readFileSync(absolute));
	if (content === null) binary++;
	else blocks.push(block(file, content));
}
if (!blocks.length) die('nothing to pack');

const parts = [[]];
let size = 0;
for (const item of blocks) {
	const bytes = Buffer.byteLength(item.body);
	if (opts.split && size && size + bytes > opts.split) {
		parts.push([]);
		size = 0;
	}
	parts.at(-1).push(item);
	size += bytes;
}

const commit = git(root, 'log', '-1', '--format=%h %s').trim();
const dirty = git(root, 'status', '--porcelain', '--untracked-files=no').trim() ? ' + uncommitted changes' : '';
const index = parts
	.flatMap((part, n) => part.map((b) => `part ${n + 1}: ${b.file} (${b.lines} lines)`))
	.join('\n');
const { dir, name, ext } = path.parse(out);
fs.mkdirSync(dir, { recursive: true });

let total = 0;
parts.forEach((part, n) => {
	const target = parts.length === 1 ? out : path.join(dir, `${name}.${n + 1}${ext}`);
	const content = [
		'=== LANTUN SOURCE SNAPSHOT, READ-ONLY ===',
		`commit: ${commit}${dirty}`,
		`part ${n + 1} of ${parts.length}`,
		'For reading and reporting only: do not send back rewritten files or patches.',
		'Cite findings as path:line, using the numbers left of the "|".',
		'',
		'--- every file in this snapshot ---',
		index,
		'',
		part.map((b) => b.body).join('')
	].join('\n');
	fs.writeFileSync(target, content);
	total += Buffer.byteLength(content);
	console.log(`${target}  ${(Buffer.byteLength(content) / 1024).toFixed(0)} KB, ${part.length} files`);
});
console.log(
	`${blocks.length} files, ${parts.length} part(s), about ${Math.round(total / 4000)}k tokens` +
		(binary ? `, ${binary} binary files left out` : '')
);
