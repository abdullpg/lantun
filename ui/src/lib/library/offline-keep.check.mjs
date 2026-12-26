// Self-check: songs kept for offline are deleted only by their own "Clear cache" button. A quality
// change once called clearCaches() and took the whole long-term audio cache with it.
//
//     node ui/src/lib/library/offline-keep.check.mjs
import { readFileSync } from 'node:fs';

function ok(cond, what) {
	if (!cond) throw new Error(`FAIL: ${what}`);
}

/** The text of a function, from its signature to the closing brace at the same indent. */
function body(path, signature) {
	const src = readFileSync(new URL(path, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
	const at = src.indexOf(signature);
	ok(at >= 0, `${signature} is in ${path}`);
	const indent = src.slice(src.lastIndexOf('\n', at) + 1, at).match(/^\s*/)[0];
	return src.slice(at, src.indexOf(`\n${indent}}`, at));
}

const dialog = '../components/settings/SettingsDialog.svelte';
ok(
	!body(dialog, 'async function setQuality').includes('clearCaches'),
	'changing quality clears no cache: the backend already drops the stream URLs'
);
ok(
	!body('../../../../src-tauri/src/state/streams.rs', 'pub fn clear_caches').includes('playcache::clear'),
	'the streaming cache button leaves offline songs alone'
);
ok(
	body(dialog, 'async function clearLongCache').includes('longCacheConfirm'),
	'deleting offline songs asks twice'
);

console.log('ok');
