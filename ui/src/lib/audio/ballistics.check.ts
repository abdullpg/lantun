// Self-check for `ballistics.ts`, run by `pnpm test`:
//
//     node --experimental-strip-types ui/src/lib/audio/ballistics.check.ts
//
// Prints "ok" and exits 0, or throws on the first broken invariant.
import { FRAME, follow, hop } from './ballistics.ts';

function ok(cond: boolean, what: string): void {
	if (!cond) throw new Error(`FAIL: ${what}`);
}

ok(FRAME > 1000 / 60 && FRAME < 2000 / 60, 'every second frame at 60 Hz');

// Time based: two half steps land where one whole step does.
ok(Math.abs(follow(follow(0, 1, 20), 1, 20) - follow(0, 1, 40)) < 1e-9, 'independent of frame rate');
ok(follow(0, 1, 40) > 1 - follow(1, 0, 40), 'rises faster than it falls');
ok(follow(0, 1, 1e6) <= 1 && follow(1, 0, 1e6) >= 0, 'never past the target');
ok(follow(0.4, 0.4, 33) === 0.4, 'rests on its target');

let prev = 0;
let falling = false;
for (let ms = 0; ms <= 900; ms += 5) {
	const y = hop(ms);
	ok(y >= 0 && y <= 1, 'a hop stays between the line and its height');
	ok(Math.abs(y - prev) < 0.12, 'no jumps');
	if (y < prev) falling = true;
	else if (falling) ok(y === prev, 'one hop, no rebound');
	prev = y;
}
ok(hop(120) === 1 && hop(900) === 0, 'peaks once and ends');

console.log('ok');
