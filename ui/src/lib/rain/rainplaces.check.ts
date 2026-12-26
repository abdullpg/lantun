// node --experimental-strip-types src/lib/rainplaces.check.ts
import { CREDITS, isPlace, PLACES, savedView, veil } from './rainplaces.ts';

function ok(cond: boolean, what = 'broken'): void {
	if (!cond) throw new Error(what);
}
// @ts-ignore: the app has no node types, the checks run under node.
import { existsSync } from 'node:fs';

// The drawn street is gone: what was saved for it, or anything unknown, opens on the harbour.
ok(savedView('street') === 'harbor', `savedView('street')`);
ok(savedView(undefined) === 'harbor', `savedView(undefined)`);
ok(savedView(42) === 'harbor', `savedView(42)`);
for (const kept of ['cover', 'photo', 'video', ...PLACES]) ok(savedView(kept) === kept, `savedView(kept)`);
ok(isPlace('road') && !isPlace('cover'));

// Every place has its clip, its first frame and somebody to thank.
for (const place of PLACES) {
	for (const ext of ['webm', 'jpg']) ok(existsSync(new URL(`../../../static/rain/${place}.${ext}`, import.meta.url)), `${place}.${ext}`);
	ok(!!CREDITS[place], place);
}
// Dark text on a light page needs the night scene faded far into the page; white text much less.
for (const filmed of [true, false])
	for (const pages of [true, false]) {
		ok(veil(filmed, pages, true) >= 0.75, `light ${filmed} ${pages}`);
		ok(veil(filmed, pages, false) < veil(filmed, pages, true), `dark under light ${filmed} ${pages}`);
	}
ok(veil(true, false, false) >= 0.25 && veil(true, false, false) < veil(true, true, false), 'player keeps the scene');
console.log('ok');
