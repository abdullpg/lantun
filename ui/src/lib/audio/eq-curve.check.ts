// Self-check for `eq-curve.ts`: `node --experimental-strip-types ui/src/lib/audio/eq-curve.check.ts`
import { ISO_31, biquad, clampBand, curve, dbToY, fmtDb, fmtFreq, freqToX, graphicBands, legacyToState, responseDb, signedDb, typedNumber, xToFreq, yToDb, type EqBand, type EqState } from './eq-curve.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(`broken: ${what}`);
}
const near = (a: number, b: number, tol: number, what: string) => ok(Math.abs(a - b) <= tol, `${what}: ${a} vs ${b}`);
const FS = 48000;
const at = (type: any, f: number, g: number, q: number, probe = f) => responseDb(biquad(type, FS, f, g, q), FS, [probe])[0];

for (const f of [100, 1000, 8000]) {
	for (const g of [-12, 6, 18]) {
		near(at('peak', f, g, 1.4), g, 1e-9, `peak at f0 = g (${f},${g})`);
		near(at('lowshelf', f, g, 0.7071), g / 2, 1e-9, 'lowshelf at f0 = g/2');
		near(at('highshelf', f, g, 0.7071), g / 2, 1e-9, 'highshelf at f0 = g/2');
	}
	near(at('lowpass', f, 0, Math.SQRT1_2), -3.0103, 1e-3, 'lowpass -3 dB');
	near(at('highpass', f, 0, Math.SQRT1_2), -3.0103, 1e-3, 'highpass -3 dB');
	near(at('bandpass', f, 0, 2), 0, 1e-9, 'bandpass 0 dB at f0');
	ok(at('notch', f, 0, 2) < -60, 'notch deep at f0');
}
near(at('lowshelf', 1000, 12, 0.7071, 20), 12, 0.3, 'lowshelf full gain far below');
near(at('highshelf', 1000, 12, 0.7071, 20000), 12, 0.3, 'highshelf full gain far above');
near(at('peak', 1000, 0, 1, 3000), 0, 1e-9, 'gain 0 peak is flat');

const band = (o: Partial<EqBand> = {}): EqBand => ({ on: true, type: 'peak', f: 1000, g: 6, q: 1, ...o });
const st = (bands: EqBand[], o: Partial<EqState> = {}): EqState => ({ on: true, preamp: 0, out: 0, mode: 'parametric', bands, ...o });
const flat = curve(st([band({ g: 0 })]));
ok(flat.freqs.length === 384 && flat.db.every((d) => Math.abs(d) < 1e-9), 'flat curve is 0 dB');
near(flat.freqs[0], 20, 1e-9, 'starts at 20 Hz');
near(flat.freqs[383], 20000, 1e-6, 'ends at 20 kHz');

const a = curve(st([band({ f: 200, g: 5 })])), b = curve(st([band({ f: 3000, g: -7, q: 3 })]));
const ab = curve(st([band({ f: 200, g: 5 }), band({ f: 3000, g: -7, q: 3 })], { preamp: -2 }));
ok(ab.db.every((d, i) => Math.abs(d - (a.db[i] + b.db[i] - 2)) < 1e-9), 'superposition plus preamp');
ok(curve(st([band({ on: false, g: 12 })])).db.every((d) => d === 0), 'off band ignored');
ok(curve(st([band()], { on: false })).db.every((d) => d === 0), 'state off is flat');

const c = clampBand({ f: 5, g: 99, q: 0 });
ok(c.f === 20 && c.g === 24 && c.q === 0.1, 'clamp');
const n = clampBand({ f: NaN, g: NaN, q: NaN, type: 'bogus' as any });
ok(n.f === 1000 && n.g === 0 && n.q === 1 && n.type === 'peak', 'NaN falls back');
ok(curve(st([])).db.length === 384, 'empty bands');
ok(curve(st([band({ f: NaN, g: NaN, q: NaN })])).db.every(Number.isFinite), 'NaN band is finite');
ok(curve(null as any).db.length === 384 && responseDb(biquad('peak', NaN, 1000, 3, 1), NaN, []).length === 0, 'junk input does not throw');
ok(curve(st(Array.from({ length: 50 }, () => band())), FS, 8).db.length === 8, 'more than 32 bands do not throw');

ok(ISO_31.length === 31 && ISO_31.every((v, i) => i === 0 || v > ISO_31[i - 1]), 'ISO_31 ascending');
ok(ISO_31[0] === 20 && ISO_31[30] === 20000 && ISO_31[17] === 1000, 'ISO_31 anchors');
ok(graphicBands('graphic10').length === 10 && graphicBands('graphic15').length === 15 && graphicBands('graphic31').length === 31, 'graphic counts');
ok(graphicBands('parametric').length === 0, 'parametric starts empty');
near(graphicBands('graphic10')[0].q, Math.SQRT2, 1e-12, '1 octave Q = sqrt2');
near(graphicBands('graphic31')[0].q, 4.318, 1e-3, '1/3 octave Q');

const leg = legacyToState([1, -2, 3, 0, 0, 0, 0, 0, 0, -12]);
ok(leg.bands.length === 10 && leg.bands[0].g === 1 && leg.bands[2].g === 3 && leg.bands[9].g === -12, 'legacy gains kept');
ok(leg.bands[0].f === 31 && leg.bands[1].f === 62, 'legacy centers match Rust EQ_BANDS');
ok(legacyToState([]).bands.length === 10 && !legacyToState([]).on, 'legacy empty is flat and off');

near(xToFreq(freqToX(1234, 800), 800), 1234, 1e-6, 'x/freq roundtrip');
near(freqToX(20, 100), 0, 1e-9, 'x of 20 Hz');
near(freqToX(20000, 100), 100, 1e-9, 'x of 20 kHz');
near(yToDb(dbToY(7, 200, 12), 200, 12), 7, 1e-9, 'y/db roundtrip');
ok(dbToY(12, 200, 12) === 0 && dbToY(-12, 200, 12) === 200, 'y ends');
ok(fmtFreq(1000) === '1 kHz' && fmtFreq(63) === '63 Hz' && fmtDb(3) === '+3.0 dB' && fmtDb(NaN) === '–', 'formatting');
ok(signedDb(1) === '+1.0' && signedDb(-1.34) === '−1.3' && signedDb(-0.01) === '0.0', 'gain sign');
ok(typedNumber('−1,5') === -1.5 && typedNumber('+2') === 2 && Number.isNaN(typedNumber('')), 'typed gain');
console.log('ok');
