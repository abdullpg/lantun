// node --experimental-strip-types src/lib/flood.check.ts
import { bob, G, newSwell, omega, ride, stepBubbles, stepSwell, swellAt, type Bubble } from './flood.ts';

function ok(cond: boolean, what = 'broken'): void {
	if (!cond) throw new Error(what);
}

// Dispersion: omega^2 = g k tanh(k h). Deep water forgets the bottom; shallow goes at root gh.
const k = (2 * Math.PI) / 300;
ok(Math.abs(omega(k, 10_000) - Math.sqrt(G * k)) < 1e-9);
ok(Math.abs(omega(k, 2) / k - Math.sqrt(G * 2)) < 0.5);
ok(omega(k, 0) === 0, `omega(k, 0)`);

// No water, no swell; deep water swells, but never wildly.
ok(swellAt(100, newSwell(), 0, 1) === 0, `swell on dry floor`);
let most = 0;
const run = newSwell();
for (let t = 0; t < 20; t += 0.3, stepSwell(run, 0.3, 600))
	for (let x = 0; x < 2000; x += 7) most = Math.max(most, Math.abs(swellAt(x, run, 600, 1)));
ok(most > 4 && most < 14, `swell ${most}`);
// An hour up, then the water rises: the surface must not leap between frames.
const late = newSwell();
stepSwell(late, 3600, 11);
let before = swellAt(300, late, 11, 1);
for (let depth = 11; depth < 400; depth += 13 / 30) {
	stepSwell(late, 1 / 30, depth);
	const now = swellAt(300, late, depth, 1);
	ok(Math.abs(now - before) < 3, `leap ${now - before} at depth ${depth}`);
	before = now;
}

// A floating thing is drawn to the water with a little overshoot, and survives a long frame.
const s = { y: 0, v: 0 };
let peak = 0;
for (let i = 0; i < 300; i++) {
	bob(s, 10, 1 / 60);
	peak = Math.max(peak, s.y);
}
ok(Math.abs(s.y - 10) < 0.05 && peak > 10 && peak < 16, `${s.y} ${peak}`);
for (let i = 0; i < 100; i++) bob(s, -5, 0.2);
ok(Math.abs(s.y + 5) < 0.05, `long frames ${s.y}`);

// Bubbles rise and are gone once they reach the surface.
let bubbles: Bubble[] = [{ x: 50, y: 200, r: 3, phase: 0 }];
bubbles = stepBubbles(bubbles, 0.1, () => 100);
ok(bubbles.length === 1 && bubbles[0].y < 200);
for (let i = 0; i < 100; i++) bubbles = stepBubbles(bubbles, 0.1, () => 100);
ok(bubbles.length === 0, `bubbles.length`);
// What sits together rides together: a cover and its caption, a title and its artist, must never
// close the little gap between them, wherever the waterline lies.
const pairs = [
	[{ x: 534, bottom: 577 }, { x: 532, bottom: 605 }],
	[{ x: 69, bottom: 509 }, { x: 69, bottom: 532 }]
];
for (const [above, below] of pairs)
	for (let still = 60; still < 760; still += 7)
		for (let t = 0; t < 12; t += 0.25) {
			// A wave of up to a dozen pixels either side of rest.
			const water = still + 12 * Math.sin(t * 2.3 + still);
			const a = ride(above.x, above.bottom, water, still, t);
			const b = ride(below.x, below.bottom, water, still, t);
			ok(Math.abs(a.lift - b.lift) < 5 && Math.abs(a.drift - b.drift) < 1.5, `apart ${still} ${t} ${a.lift - b.lift} ${a.drift - b.drift}`);
		}
// Nothing above the water moves, and what is well under still moves enough to be seen.
ok(ride(300, 100, 400, 420, 3).lift === 0 && ride(300, 100, 400, 420, 3).sway === 0, 'dry things hold still');
let low = 99;
let high = -99;
for (let t = 0; t < 12; t += 0.1) {
	const { lift } = ride(300, 700, 120, 120, t);
	low = Math.min(low, lift);
	high = Math.max(high, lift);
}
ok(high - low > 7, `barely moves ${high - low}`);
console.log('ok');
