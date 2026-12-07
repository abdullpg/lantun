// Self-check for `viz.ts`: `node --experimental-strip-types ui/src/lib/viz.check.ts`
import { ISO_31 } from './eq-curve.ts';
import { VIZ_DEFAULT, VIZ_STYLES, drawViz, ease, posOf, readViz, resample } from './viz.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(`broken: ${what}`);
}

ok(JSON.stringify(readViz(null)) === JSON.stringify(VIZ_DEFAULT) && readViz('{').style === 'area' && readViz('null').height === 120, 'defaults');
const s = readViz('{"style":"bars","height":9999,"lo":33,"custom":"red","peaks":false}');
ok(s.style === 'bars' && s.height === 240 && s.lo === 20 && s.custom === VIZ_DEFAULT.custom && !s.peaks, 'each field on its own');
ok(posOf(20, 20, 2000) === 0 && Math.abs(posOf(200, 20, 2000) - 0.5) < 1e-12, 'log position');

// Monotone: a step never overshoots, and rising bands give a rising curve.
const step = resample(ISO_31.map((_, i) => (i < 15 ? 0.2 : 0.8)), 400, 20, 20000);
ok(step.every((v, i) => v >= 0.2 - 1e-9 && v <= 0.8 + 1e-9 && (!i || v >= step[i - 1] - 1e-9)), 'no overshoot');
const ramp = ISO_31.map((_, i) => i / 30);
const r = resample(ramp, 31, 20, 20000);
ok(r[0] === 0 && Math.abs(r[30] - 1) < 1e-9, 'ends');
ok(resample(ramp, 8, 1000, 20000)[0] > 0.5, 'a narrower range starts higher up');

let e = ease([0], [1], 33, 0.35);
ok(e.moving && e.values[0] > 0 && e.values[0] < 1, 'on the way');
for (let i = 0; i < 200; i++) e = ease(e.values, [0], 33, 1);
ok(!e.moving && e.values[0] === 0, 'arrives, so the loop can stop');

// Every style draws inside the canvas.
for (const style of VIZ_STYLES) {
	const points: [number, number][] = [];
	let marks = 0;
	const ctx = {
		fillStyle: '', strokeStyle: '', globalAlpha: 1, lineWidth: 1, lineJoin: 'round' as const,
		beginPath() {}, closePath() {},
		fill: () => void marks++, stroke: () => void marks++,
		moveTo: (x: number, y: number) => void points.push([x, y]),
		lineTo: (x: number, y: number) => void points.push([x, y]),
		fillRect: (x: number, y: number, w: number, h: number) => void (marks++, points.push([x, y], [x + w, y + h]))
	};
	drawViz(ctx, 600, 100, ISO_31.map(() => 1), ISO_31.map(() => 1), { ...VIZ_DEFAULT, style }, 'red', 1);
	ok(marks > 0 && points.every(([x, y]) => x >= 0 && x <= 600 && y >= -1 && y <= 101), `${style} stays inside`);
	ok(ctx.globalAlpha === 1 || style !== 'bars', 'alpha restored');
}
console.log('ok');
