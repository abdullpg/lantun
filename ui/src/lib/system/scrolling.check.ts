// Self-check for `scrolling.ts`, run by `pnpm test`:
//
//     node --experimental-strip-types ui/src/lib/system/scrolling.check.ts
//
// Prints "ok" and exits 0, or throws on the first broken invariant.
import { noteScroll, scrolling, selfScroll } from './scrolling.ts';

function eq(got: boolean, want: boolean, what: string): void {
	if (got !== want) throw new Error(`FAIL: ${what}`);
}

const box = { scrollTop: 0 };
eq(scrolling(), false, 'quiet at start');

selfScroll(box, 400);
box.scrollTop = 400.5; // engines round
noteScroll({ target: box });
eq(scrolling(), false, "the app's own jump does not count");

selfScroll(box, 800);
box.scrollTop = 700;
noteScroll({ target: box });
eq(scrolling(), true, 'the reader moved it before the event arrived');

await new Promise((r) => setTimeout(r, 170));
eq(scrolling(), false, 'off 150 ms after the last');
noteScroll({ target: box });
eq(scrolling(), true, 'a user scroll counts on a box we moved earlier');

console.log('ok');
