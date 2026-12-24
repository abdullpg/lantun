import { CAT, catAt, daylight, floodLine, frogAt, toPicture, walkerAt, whoAt, STREET_H, STREET_W } from './rainscene.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(what);
}

// The cat sits, leaps under gravity, and lands exactly on the other spot.
ok(catAt(3).x === CAT.from && catAt(3).air === 0, 'sits');
const mid = catAt(CAT.wait + CAT.flight / 2);
ok(Math.abs(mid.y + CAT.rise) < 0.01 && Math.abs(mid.x - (CAT.from + CAT.to) / 2) < 0.01, 'apex halfway');
ok(Math.abs(CAT.flight - 2 * Math.sqrt((2 * CAT.rise) / CAT.g)) < 1e-9, 'flight time is what gravity gives');
ok(catAt(CAT.wait + CAT.flight + 0.1).x === CAT.to, 'lands');
ok(catAt(CAT.half + CAT.wait + CAT.flight + 0.1).x === CAT.from, 'and leaps back');
let last = catAt(0);
for (let t = 0; t < CAT.half * 2; t += 1 / 60) {
	const now = catAt(t);
	ok(Math.hypot(now.x - last.x, now.y - last.y) < 8, 'never teleports');
	last = now;
}
// The walker keeps a walking pace, and the legs are tied to the ground covered.
const a = walkerAt(2)!;
const b = walkerAt(3)!;
ok(Math.abs(Math.abs(b.x - a.x) - 56) < 0.01, 'about 1.4 m a second');
ok(Math.abs(b.step - a.step) > 1, 'legs move with it');
ok(walkerAt(40) === null, 'the street is empty in between');
ok(frogAt(0.2) !== null && frogAt(10) === null, 'a frog, now and then');
ok(daylight(12) > 0.9 && daylight(1) === 0, 'noon and night');
// A click lands where it looks like it does: the middle of the window is the middle of the picture.
const [mx, my] = toPicture(800, 450, 1600, 900, 0);
ok(mx === STREET_W / 2 && my === STREET_H / 2, 'centre to centre');
ok(whoAt(CAT.from, STREET_H * 0.74 - 64, 3) === 'cat', 'the cat can be spoken to');
ok(whoAt(20, 20, 3) === null, 'the sky cannot');
ok(floodLine(1) < floodLine(0) - 100, 'the flood climbs');
console.log('ok');
