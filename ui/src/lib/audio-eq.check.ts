// Self-check for `audio-eq.ts`: `node --experimental-strip-types ui/src/lib/audio-eq.check.ts`
import { biquad, curve, graphicBands, responseDb, type EqMode, type EqState } from './eq-curve.ts';
import { level01, noPeaks, remapMode, sameEq, stepPeaks, throttleLatest } from './audio-eq.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(`broken: ${what}`);
}

const state = (mode: EqMode, gains: (f: number) => number): EqState => ({
	on: true,
	preamp: -3,
	out: 0,
	mode,
	bands: graphicBands(mode).map((b) => ({ ...b, g: gains(b.f) }))
});
const at = (s: EqState, f: number) =>
	s.bands.reduce((sum, b) => sum + responseDb(biquad(b.type, 48000, b.f, b.g, b.q), 48000, [f])[0], 0);

// Mode change keeps the curve.
const bass = state('graphic10', (f) => (f < 200 ? 6 : f > 5000 ? -4 : 0));
for (const mode of ['graphic15', 'graphic31'] as const) {
	const next = remapMode(bass, mode);
	ok(next.mode === mode && next.preamp === -3 && next.bands.length === graphicBands(mode).length, 'shape');
	for (const b of next.bands) ok(Math.abs(at(next, b.f) - at(bass, b.f)) < 0.5, `${mode} at ${b.f}: ${at(next, b.f)} vs ${at(bass, b.f)}`);
	// And nowhere in between does it leap.
	const [a, c] = [curve(bass, 48000, 128).db, curve(next, 48000, 128).db];
	ok(a.every((v, i) => Math.abs(v - c[i]) < 3), `${mode} stays close between centres`);
}
ok(remapMode(state('graphic31', () => 0), 'graphic10').bands.every((b) => b.g === 0), 'flat stays flat');
const para = remapMode(bass, 'parametric');
ok(sameEq({ ...para, mode: bass.mode }, bass) && para.bands !== bass.bands && para.bands[0] !== bass.bands[0], 'parametric keeps a copy');

// Analyzer scale and peaks.
ok(level01(0) === 1 && level01(-90) === 0 && level01(-45) === 0.5 && level01(NaN) === 0 && level01(-200) === 0, 'level01');
let p = stepPeaks(noPeaks(), [-10], 5000);
p = stepPeaks(p, [-80], 5900);
ok(p.db[0] === -10, 'held for a second');
p = stepPeaks(p, [-80], 6500);
ok(Math.abs(p.db[0] + 20) < 1e-9, `falls only after the hold: ${p.db[0]}`);
p = stepPeaks(p, [-80], 7000);
ok(Math.abs(p.db[0] + 30) < 1e-9, `20 dB per second: ${p.db[0]}`);
p = stepPeaks(p, [-25], 60000);
ok(p.db[0] === -25, 'never under the live level');

// Throttle: first at once, the last one always arrives.
const sent: number[] = [];
let value = 0;
const send = throttleLatest(() => sent.push(value), 10);
for (value = 1; value <= 5; value++) send();
value = 9;
setTimeout(() => {
	ok(sent.join() === '1,9', `throttle sent ${sent.join()}`);
	console.log('ok');
}, 60);
