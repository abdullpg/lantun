// Try the setup without touching this PC: everything happens in a throwaway folder under %TEMP%.
//   node installer/coba.mjs [fresh|older|same|newer|uninstall] [--build] [--no-run]
//   --update      the way the app's updater starts it (use with "older")
//   --no-webview  the screen a PC without WebView2 gets
import { execFileSync, spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, truncateSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const target = join(root, 'target');
const exe = join(target, 'release', process.platform === 'win32' ? 'LantunSetup.exe' : 'LantunSetup');
const VERSIONS = { older: '2.2912.122751', same: null, newer: '2.101.80000', uninstall: null };

const scene = process.argv.slice(2).find((a) => !a.startsWith('--')) ?? 'fresh';
if (scene !== 'fresh' && !(scene in VERSIONS)) throw new Error(`unknown scene: ${scene}`);

if (process.argv.includes('--build') || !existsSync(exe)) {
	execFileSync('node', [join(here, 'data.mjs')], { stdio: 'inherit' });
	// no LANTUN_PAYLOAD: a setup without the app inside can only ever work in a sandbox
	const env = { ...process.env, CARGO_TARGET_DIR: target };
	delete env.LANTUN_PAYLOAD;
	execFileSync('cargo', ['build', '--release', '--manifest-path', join(here, 'Cargo.toml')], { stdio: 'inherit', env });
	cpSync(join(target, 'release', process.platform === 'win32' ? 'lantun-setup.exe' : 'lantun-setup'), exe);
}

const box = join(tmpdir(), `LantunSetupSandbox-${scene}`);
const marker = join(box, '.lantun-sandbox');
if (existsSync(box)) {
	if (!existsSync(marker)) throw new Error(`${box} exists and isn't a sandbox; not touching it`);
	rmSync(box, { recursive: true, force: true });
}
mkdirSync(box, { recursive: true });
writeFileSync(marker, 'Made by installer/coba.mjs. Safe to delete.\n');

// What gets "installed": a copy of the real app's files when there is one (read only), else stand-ins.
const payload = join(box, 'payload');
const real = join(process.env.LOCALAPPDATA ?? '', 'Lantun');
mkdirSync(payload);
for (const name of ['lantun.exe', 'libmpv-2.dll', 'vcruntime']) {
	if (existsSync(join(real, name))) cpSync(join(real, name), join(payload, name), { recursive: true });
}
if (!existsSync(join(payload, 'lantun.exe'))) writeFileSync(join(payload, 'lantun.exe'), 'stand-in');

// Stand-in profile folders, so "wipe it all" has something to delete.
for (const dir of ['Roaming', 'Local']) {
	mkdirSync(join(box, dir, 'com.limusic.desktop'), { recursive: true });
	writeFileSync(join(box, dir, 'com.limusic.desktop', 'stand-in.db'), 'pretend library');
}

if (scene !== 'fresh') {
	const conf = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
	const version = VERSIONS[scene] ?? conf.version;
	const install = join(box, 'Local', 'Lantun');
	mkdirSync(install, { recursive: true });
	// the same files as the payload, so sizes read like a real PC; "older" is a little smaller
	cpSync(payload, install, { recursive: true });
	const exeIn = join(install, 'lantun.exe');
	if (scene === 'older' && statSync(exeIn).size > 2_000_000) truncateSync(exeIn, statSync(exeIn).size - 831_488);
	const files = readdirSync(install, { recursive: true, withFileTypes: true })
		.filter((f) => f.isFile())
		.map((f) => relative(install, join(f.parentPath, f.name)).replaceAll('\\', '/'));
	const shortcuts = ['StartMenu', 'Desktop'].map((dir) => {
		mkdirSync(join(box, dir), { recursive: true });
		const link = join(box, dir, 'Lantun.lnk');
		writeFileSync(link, 'stand-in');
		return link;
	});
	writeFileSync(join(install, 'install-manifest.json'), JSON.stringify({ version, files, shortcuts }, null, 2));
	writeFileSync(join(box, 'registry.json'), JSON.stringify({ version, location: install, msi: false }));
}

console.log(`sandbox: ${box}`);
if (!process.argv.includes('--no-run')) {
	const args = ['--sandbox', box, '--payload', payload, ...(scene === 'uninstall' ? ['--uninstall'] : [])];
	if (process.argv.includes('--update')) args.push('--update');
	const env = process.argv.includes('--no-webview') ? { ...process.env, LANTUN_NO_WEBVIEW2: '1' } : process.env;
	spawn(exe, args, { detached: true, stdio: 'ignore', env }).unref();
}
