// Put Lantun's name into the translations. Run it again after taking locale files from upstream:
//   node scripts/rename-brand.mjs
// Only strings about this app are renamed. Limusic's services (lyrics, their accounts and review,
// the community Discord, the phone app) and its author's donation page keep their name.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const KEEP = [
	'limusic.',
	'lyrics_editor.',
	'review.',
	'team.',
	'try_native.',
	'lyrics.',
	'nav.discord',
	'settings.tabs.contributing_hint',
	'settings.tabs.devices_hint',
	'settings.devices.intro',
	'settings.devices.step_open',
	'settings.about.kofi_hint',
	'backup.kind_connections_hint'
];
const keep = (key) => KEEP.some((k) => (k.endsWith('.') ? key.startsWith(k) : key === k));

function walk(node, path) {
	let changed = 0;
	for (const [name, value] of Object.entries(node)) {
		const key = path ? `${path}.${name}` : name;
		if (typeof value !== 'string') changed += walk(value, key);
		else if (!keep(key)) {
			const next = value.replace(/Limusic(?! Lyrics)/g, 'Lantun');
			if (next !== value) {
				node[name] = next;
				changed++;
			}
		}
	}
	return changed;
}

const dir = fileURLToPath(new URL('../ui/src/lib/locales/', import.meta.url));
let total = 0;
for (const file of readdirSync(dir).filter((f) => f.endsWith('.json'))) {
	const path = join(dir, file);
	const text = readFileSync(path, 'utf8');
	const data = JSON.parse(text);
	const changed = walk(data, '');
	if (!changed) continue;
	const eol = text.includes('\r\n') ? '\r\n' : '\n';
	const out = JSON.stringify(data, null, '\t').replaceAll('\n', eol) + (text.endsWith('\n') ? eol : '');
	writeFileSync(path, out);
	total += changed;
}
console.log(`${total} strings renamed`);
