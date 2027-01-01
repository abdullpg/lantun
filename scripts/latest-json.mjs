// Write target/release/bundle/latest.json, which the in-app updater reads, from the signed
// LantunSetup of the version in tauri.conf.json. Used by release-windows.sh and the release workflow.
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (path) => readFileSync(join(root, path), 'utf8');
const version = JSON.parse(read('src-tauri/tauri.conf.json')).version;
const log = read('CHANGELOG.md').split(/^## /m);
const notes = (log.find((s) => s.startsWith(version + ' ')) ?? '').split('\n').slice(1).join('\n').trim();

const name = `LantunSetup_${version}_x64.exe`;
writeFileSync(
	join(root, 'target/release/bundle/latest.json'),
	JSON.stringify(
		{
			version,
			notes,
			pub_date: new Date().toISOString(),
			platforms: {
				// our own installer: the updater passes it /UPDATE, and it swaps the files and reopens
				'windows-x86_64': {
					// throws when the signature is missing: no latest.json is better than a broken one
					signature: read(`target/release/bundle/lantun-setup/${name}.sig`).trim(),
					url: `https://github.com/abdullpg/lantun/releases/download/lantun-v${version}/${name}`
				}
			}
		},
		null,
		2
	)
);
console.log('latest.json written for', version);
