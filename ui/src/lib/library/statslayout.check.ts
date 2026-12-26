// Self-check for the Stats page arrangement (`statslayout.ts`), run by `pnpm test`:
//
//     node --experimental-strip-types ui/src/lib/library/statslayout.check.ts
//
// Prints "ok" and exits 0, or throws on the first broken invariant.
import { defaultLayout, isDefault, move, parseLayout, toggle, visible } from './statslayout.ts';

function eq<T>(got: T, want: T, what: string): void {
	const [g, w] = [JSON.stringify(got), JSON.stringify(want)];
	if (g !== w) throw new Error(`FAIL: ${what}: got ${g}, want ${w}`);
}

eq(parseLayout(null), defaultLayout(), 'nothing stored is the default');
eq(parseLayout('not json'), defaultLayout(), 'corrupt storage degrades to the default');
eq(isDefault(defaultLayout()), true, 'default is default');

// A saved order missing a newer section gets it at the end; strangers and repeats are dropped.
eq(
	parseLayout('{"order":["when","bogus","when","activity"],"hidden":["nope","albums"]}'),
	{ order: ['when', 'activity', 'hours', 'artists', 'albums'], hidden: ['albums'] },
	'tolerant parse'
);

let l = defaultLayout();
eq(move(l, 'activity', -1), l, 'the first stays first');
eq(move(l, 'when', 1), l, 'the last stays last');
l = move(l, 'artists', -1);
eq(l.order, ['activity', 'artists', 'hours', 'albums', 'when'], 'one step up');
eq(isDefault(l), false, 'reordered is not default');

l = toggle(l, 'albums');
eq(visible(l), ['activity', 'artists', 'hours', 'when'], 'hidden section is not drawn');
eq(toggle(l, 'albums').hidden, [], 'toggled back');

console.log('ok');
