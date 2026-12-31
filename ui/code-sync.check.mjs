// node ui/code-sync.check.mjs
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('./code-sync.mjs', import.meta.url));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'code-sync-'));
const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });

try {
	const out = path.join(temp, 'src.txt');
	execFileSync(process.execPath, [script, '--include', 'src-tauri\\src\\app', '--split', '8', '--out', out]);
	const parts = fs.readdirSync(temp).sort();
	assert.ok(parts.length > 1, 'split into parts');
	const all = parts.map((p) => fs.readFileSync(path.join(temp, p), 'utf8')).join('');
	assert.match(all, /=== FILE: src-tauri\/src\/app\/paths\.rs ===\n +1\| /, 'numbered lines');
	assert.ok(!all.includes('=== FILE: CLAUDE.md'), 'untracked files stay home');

	assert.match(run('--exlude', 'x').stderr, /unknown option/);
	assert.match(run('--include', 'no/such', '--out', out).stderr, /nothing tracked/);
	assert.match(run('--include', 'ui', '--out', 'README.md').stderr, /tracked file/);
	console.log('code-sync ok');
} finally {
	fs.rmSync(temp, { recursive: true, force: true });
}
