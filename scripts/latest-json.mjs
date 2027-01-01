// Write target/release/bundle/latest.json, which the in-app updater reads, from the signed
// installers of the version in tauri.conf.json. Used by release-windows.sh and the release workflow.
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (path) => readFileSync(join(root, path), 'utf8');
const version = JSON.parse(read('src-tauri/tauri.conf.json')).version;
const log = read('CHANGELOG.md').split(/^## /m);
const notes = (log.find((s) => s.startsWith(version + ' ')) ?? '').split('\n').slice(1).join('\n').trim();

// throws when a signature is missing: no latest.json is better than a broken one
const entry = (kind, name) => ({
	signature: read(`target/release/bundle/${kind}/${name}.sig`).trim(),
	url: `https://github.com/abdullpg/lantun/releases/download/lantun-v${version}/${name}`
});
writeFileSync(
	join(root, 'target/release/bundle/latest.json'),
	JSON.stringify(
		{
			version,
			notes,
			pub_date: new Date().toISOString(),
			platforms: {
				// our own installer: the updater passes it /UPDATE, and it swaps the files and reopens
				'windows-x86_64': entry('lantun-setup', `LantunSetup_${version}_x64.exe`),
				// an app installed from the .msi asks for this one first; without it, it would be
				// handed LantunSetup, which refuses to touch an .msi install
				'windows-x86_64-msi': entry('msi', `Lantun_${version}_x64_en-US.msi`)
			}
		},
		null,
		2
	)
);
console.log('latest.json written for', version);
