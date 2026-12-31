// Builds installer/dist from the repo itself, so the setup never carries its own copy of the
// version, links, changelog, licence, seek-wave maths or art. Run before cargo: node installer/data.mjs
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => readFileSync(join(root, p), 'utf8').replace(/\r/g, '');
const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
const repo = conf.plugins.updater.endpoints[0].match(/https:\/\/github\.com\/[^/]+\/[^/]+/)[0];

const changelog = read('CHANGELOG.md');
const latest = changelog.split(/^## /m)[1];
const bullets = (title) =>
	(latest.split(`### ${title}\n`)[1] ?? '').split(/^###/m)[0].split('\n').filter((l) => l.startsWith('- ')).map((l) => l.slice(2));
// Every release, newest first. Order in this file is release order: the version numbers are not
// sortable (2.101.x, 1 January, is "smaller" than 2.2912.x, 29 December).
const history = changelog.split(/^## /m).slice(1).flatMap((s) => {
	const head = s.match(/^(\d\S+) \((\d{4}-\d\d-\d\d)\)/);
	if (!head) return [];
	const title = s.match(/^\*\*(.+?)\*\*/m)?.[1] ?? '';
	return [{ version: head[1], date: head[2], title, changes: s.split('\n').filter((l) => l.startsWith('- ')).length }];
});
const data = { history, version: conf.version, repo, news: { id: bullets('Sorotan'), en: bullets('Highlights') }, license: read('LICENSE') };
if (!data.news.id.length || !data.news.en.length) throw new Error('CHANGELOG.md: latest entry needs ### Sorotan and ### Highlights');

const flood = read('ui/src/lib/rain/flood.ts');
const water = [
	flood.match(/export const G = .*;/)[0],
	flood.match(/export const omega = .*;/)[0],
	read('ui/src/lib/motion/seekwave.ts'),
	read('ui/src/lib/rain/waterline.ts')
].join('\n');
const code = stripTypeScriptTypes(water).replace(/^import .*$/gm, '').replace(/^export /gm, '');

const out = join(root, 'installer/dist');
mkdirSync(join(out, 'assets'), { recursive: true });
writeFileSync(
	join(out, 'installer-data.js'),
	`window.DATA = ${JSON.stringify(data)};\nwindow.SEEK = (() => {\n${code}\nreturn { AMP, travel, newWater, poke, stepWater, heightAt };\n})();\n`
);
copyFileSync(join(root, 'installer/ui/index.html'), join(out, 'index.html'));
for (const [from, to] of [
	['ui/node_modules/@fontsource-variable/google-sans/files/google-sans-latin-wght-normal.woff2', 'google-sans.woff2'],
	['ui/src/lib/assets/favicon.svg', 'logo.svg'],
	['ui/static/brand/lantun-logo.js', 'lantun-logo.js'],
	...['dadu', 'bebek', 'kelereng'].map((n) => [`ui/static/benda/${n}.webp`, `${n}.webp`])
])
	copyFileSync(join(root, from), join(out, 'assets', to));
console.log(`installer/dist: ${data.version}, ${data.repo}, ${data.news.en.length} highlights`);
