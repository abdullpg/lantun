// node --experimental-strip-types src/lib/seekwave.check.ts
import { G } from '../rain/flood.ts';
import { AMP, LENGTH, SWELL, speed, travel, wave } from './seekwave.ts';

function ok(cond: boolean, what = 'broken'): void {
	if (!cond) throw new Error(what);
}
const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;

// Deep water: c² = gλ/2π, so the longer train outruns the shorter.
ok(near(speed(LENGTH), Math.sqrt((G * LENGTH) / (2 * Math.PI))), `speed ${speed(LENGTH)}`);
ok(speed(SWELL) > speed(LENGTH), 'dispersion');

// Peaked crests and flat troughs, and never past full height.
let top = 0;
let bottom = 0;
for (let t = 0; t < 12; t += 0.02)
	for (let x = 0; x < 600; x += 3) {
		top = Math.max(top, wave(x, t));
		bottom = Math.min(bottom, wave(x, t));
	}
ok(top > 0.9 && top <= 1 && top > -bottom, `height ${top} ${bottom}`);

// The short wave runs toward the playhead: its crest is further on a moment later.
const crest = (t: number, around: number) => {
	let best = around;
	for (let x = around - 12; x <= around + 12; x += 0.25) if (wave(x, t) > wave(best, t)) best = x;
	return best;
};
let from = 0;
for (let x = 100; x < 100 + LENGTH; x += 0.5) if (wave(x, 0) > wave(from || x, 0)) from = x;
ok(crest(0.05, from) > from, 'direction');

// Pinned to the line at both ends and outside it.
for (const x of [-5, 0, 400, 405]) ok(travel(x, 0.37, 0, 400) === 0, `end ${x}`);
// Barely begun, the played part is too short to stand a full wave on.
ok(Math.abs(travel(3, 0.1, 0, 6)) < 0.5, 'short');
ok(AMP >= 5, 'the wave is meant to be tall');
console.log('ok');
