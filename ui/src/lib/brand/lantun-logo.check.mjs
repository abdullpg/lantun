// Self-check for static/brand/lantun-logo.js: the motion ends on the real logo, never jumps,
// the loop closes on itself, and the outline is the one the app draws.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import '../../../static/brand/lantun-logo.js';

const { pose, DUR, PERIOD, FOOT } = globalThis.LantunLogo;
const near = (a, b, by, what) => assert.ok(Math.abs(a - b) <= by, `${what}: ${a} is not near ${b}`);

const mark = readFileSync(new URL('../components/shell/LogoMark.svelte', import.meta.url), 'utf8');
assert.ok(mark.includes(`'${FOOT}'`), 'the L outline drifted from LogoMark.svelte');

const rest = pose(DUR, 'intro');
near(rest.ball[0], 146, 0.1, 'rest x');
near(rest.ball[1], 70, 2.5, 'rest y');
near(rest.l[0], 1, 0.03, 'rest L width');
near(rest.l[1], 1, 0.03, 'rest L height');

for (const [mode, until] of [
	['intro', DUR + 13],
	['loop', PERIOD * 3]
]) {
	let was = pose(0, mode);
	for (let t = 1 / 120; t <= until; t += 1 / 120) {
		const now = pose(t, mode);
		const at = `${mode} at ${t.toFixed(3)}s`;
		assert.ok([...now.l, ...now.ball, ...now.tile, now.tint].every(Number.isFinite), `${at}: not a number`);
		assert.ok(now.ball[1] - now.ball[2] >= -8, `${at}: ball leaves the view`);
		// a ball too small to see may move anywhere
		if (now.ball[2] > 3 && was.ball[2] > 3) {
			near(now.ball[0], was.ball[0], 6, `${at}, ball x`);
			near(now.ball[1], was.ball[1], 6, `${at}, ball y`);
		}
		near(now.ball[2], was.ball[2], 3, `${at}, ball size`);
		near(now.l[1], was.l[1], 0.09, `${at}, L height`);
		was = now;
	}
}

const start = pose(0, 'loop');
const end = pose(PERIOD - 1e-6, 'loop');
near(end.ball[2], start.ball[2], 0.01, 'loop seam, ball size');
near(end.l[1], start.l[1], 0.01, 'loop seam, L height');

console.log('ok');
