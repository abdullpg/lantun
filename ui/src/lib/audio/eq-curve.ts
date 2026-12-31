// Pure EQ math (no DOM, no Svelte): RBJ biquad coefficients and the magnitude response drawn by the Audio page.
// Mirrors mpv/FFmpeg's lavfi filters (equalizer, lowshelf, highshelf, highpass, lowpass, bandpass, bandreject)
// with t=q, i.e. width = Q. Every function is total: bad input is clamped, never thrown on.

export type EqType = 'peak' | 'lowshelf' | 'highshelf' | 'lowpass' | 'highpass' | 'bandpass' | 'notch';
/** `mute` cuts the band's region out, `solo` leaves only it: for listening, absent when off. */
export type EqBand = { on: boolean; type: EqType; f: number; g: number; q: number; mute?: boolean; solo?: boolean };
export type EqMode = 'graphic10' | 'graphic15' | 'graphic31' | 'parametric';
export type EqState = { on: boolean; preamp: number; out: number; mode: EqMode; bands: EqBand[]; headphone?: string };
export type Coeffs = { b0: number; b1: number; b2: number; a1: number; a2: number };

/** A colour a band, the same on its column and on its point of the curve. */
export const bandColor = (i: number) => `oklch(0.66 0.17 ${(250 + i * 47) % 360})`;

export const EQ_LIMITS = { maxBands: 32, fMin: 20, fMax: 20000, gMin: -24, gMax: 24, qMin: 0.1, qMax: 18 } as const;
const TYPES: EqType[] = ['peak', 'lowshelf', 'highshelf', 'lowpass', 'highpass', 'bandpass', 'notch'];
const FLOOR_DB = -200;

const clamp = (v: number, lo: number, hi: number, d: number) => (Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);

export function clampBand(b: Partial<EqBand>): EqBand {
	const L = EQ_LIMITS;
	return {
		on: b.on !== false,
		type: TYPES.includes(b.type as EqType) ? (b.type as EqType) : 'peak',
		f: clamp(b.f as number, L.fMin, L.fMax, 1000),
		g: clamp(b.g as number, L.gMin, L.gMax, 0),
		q: clamp(b.q as number, L.qMin, L.qMax, 1),
		...(b.mute && { mute: true }),
		...(b.solo && { solo: true })
	};
}

/** RBJ Audio-EQ-Cookbook biquad, normalized by a0. `f` is clamped below Nyquist. */
export function biquad(type: EqType, fs: number, f: number, g: number, q: number): Coeffs {
	fs = Number.isFinite(fs) && fs > 0 ? fs : 48000;
	const band = clampBand({ type, f, g, q });
	const w0 = (2 * Math.PI * Math.min(band.f, fs * 0.499)) / fs;
	const cs = Math.cos(w0);
	const alpha = Math.sin(w0) / (2 * band.q);
	const A = Math.pow(10, band.g / 40);
	let b0 = 1, b1 = 0, b2 = 0, a0 = 1, a1 = 0, a2 = 0;
	switch (band.type) {
		case 'peak':
			b0 = 1 + alpha * A; b1 = -2 * cs; b2 = 1 - alpha * A;
			a0 = 1 + alpha / A; a1 = -2 * cs; a2 = 1 - alpha / A;
			break;
		// Shelves use alpha = sin(w0)/(2Q), beta = 2*sqrt(A)*alpha (af_biquads, width_type=q).
		// This differs from the cookbook's slope form, matching the real filter.
		case 'lowshelf': {
			const beta = 2 * Math.sqrt(A) * alpha;
			b0 = A * ((A + 1) - (A - 1) * cs + beta);
			b1 = 2 * A * ((A - 1) - (A + 1) * cs);
			b2 = A * ((A + 1) - (A - 1) * cs - beta);
			a0 = (A + 1) + (A - 1) * cs + beta;
			a1 = -2 * ((A - 1) + (A + 1) * cs);
			a2 = (A + 1) + (A - 1) * cs - beta;
			break;
		}
		case 'highshelf': {
			const beta = 2 * Math.sqrt(A) * alpha;
			b0 = A * ((A + 1) + (A - 1) * cs + beta);
			b1 = -2 * A * ((A - 1) + (A + 1) * cs);
			b2 = A * ((A + 1) + (A - 1) * cs - beta);
			a0 = (A + 1) - (A - 1) * cs + beta;
			a1 = 2 * ((A - 1) - (A + 1) * cs);
			a2 = (A + 1) - (A - 1) * cs - beta;
			break;
		}
		case 'lowpass':
			b0 = (1 - cs) / 2; b1 = 1 - cs; b2 = b0;
			a0 = 1 + alpha; a1 = -2 * cs; a2 = 1 - alpha;
			break;
		case 'highpass':
			b0 = (1 + cs) / 2; b1 = -(1 + cs); b2 = b0;
			a0 = 1 + alpha; a1 = -2 * cs; a2 = 1 - alpha;
			break;
		case 'bandpass': // constant 0 dB peak gain (csg=0)
			b0 = alpha; b1 = 0; b2 = -alpha;
			a0 = 1 + alpha; a1 = -2 * cs; a2 = 1 - alpha;
			break;
		case 'notch':
			b0 = 1; b1 = -2 * cs; b2 = 1;
			a0 = 1 + alpha; a1 = -2 * cs; a2 = 1 - alpha;
			break;
	}
	return { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 };
}

/** Exact |H(e^jw)| in dB at each frequency (floored at -200 dB so a perfect notch stays finite). */
export function responseDb(c: Coeffs, fs: number, freqs: ArrayLike<number>): number[] {
	fs = Number.isFinite(fs) && fs > 0 ? fs : 48000;
	const out: number[] = [];
	for (let i = 0; i < freqs.length; i++) {
		const w = (2 * Math.PI * (Number.isFinite(freqs[i]) ? freqs[i] : 0)) / fs;
		const c1 = Math.cos(w), s1 = Math.sin(w), c2 = Math.cos(2 * w), s2 = Math.sin(2 * w);
		const nr = c.b0 + c.b1 * c1 + c.b2 * c2, ni = -(c.b1 * s1 + c.b2 * s2);
		const dr = 1 + c.a1 * c1 + c.a2 * c2, di = -(c.a1 * s1 + c.a2 * s2);
		const m = (nr * nr + ni * ni) / (dr * dr + di * di);
		out.push(Number.isFinite(m) ? Math.max(FLOOR_DB, 10 * Math.log10(Math.max(m, 1e-30))) : 0);
	}
	return out;
}

/** n log-spaced points 20..20k. */
export function logFreqs(n: number): number[] {
	n = Math.max(2, Math.floor(Number.isFinite(n) ? n : 384));
	const { fMin, fMax } = EQ_LIMITS;
	return Array.from({ length: n }, (_, i) => fMin * Math.pow(fMax / fMin, i / (n - 1)));
}

/** Total response of the enabled bands plus preamp (a bypassed state is flat 0 dB). */
export function curve(state: EqState, fs = 48000, n = 384): { freqs: number[]; db: number[] } {
	const freqs = logFreqs(n);
	const db = new Array<number>(freqs.length).fill(0);
	if (!state || state.on === false) return { freqs, db };
	const pre = clamp(state.preamp, -48, 48, 0);
	const bands = (state.bands ?? []).slice(0, EQ_LIMITS.maxBands).map(clampBand);
	const filters = bands.filter((b) => b.on).map((b) => [b.type, b] as const);
	// The filters player/src/eq.rs adds after the bands for Mute, and for the one Solo it honours.
	for (const b of bands) if (b.mute) filters.push(['notch', b]);
	const solo = bands.find((b) => b.solo);
	if (solo) filters.push(['bandpass', solo]);
	for (const [type, b] of filters) {
		const r = responseDb(biquad(type, fs, b.f, b.g, b.q), fs, freqs);
		for (let i = 0; i < db.length; i++) db[i] += r[i];
	}
	for (let i = 0; i < db.length; i++) db[i] += pre;
	return { freqs, db };
}

// ---- display helpers ----
const LN = Math.log(EQ_LIMITS.fMax / EQ_LIMITS.fMin);
export const freqToX = (f: number, w: number) => (Math.log(clamp(f, EQ_LIMITS.fMin, EQ_LIMITS.fMax, 1000) / EQ_LIMITS.fMin) / LN) * w;
export const xToFreq = (x: number, w: number) => EQ_LIMITS.fMin * Math.exp(clamp(w > 0 ? x / w : 0, 0, 1, 0) * LN);
/** +range at the top (y=0), -range at the bottom (y=h). */
export const dbToY = (db: number, h: number, range: number) => (1 - (clamp(db, -range, range, 0) + range) / (2 * range)) * h;
export const yToDb = (y: number, h: number, range: number) => (1 - clamp(h > 0 ? y / h : 0, 0, 1, 0)) * 2 * range - range;

export const ISO_10 = [31.5, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const ISO_15 = [25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000];
export const ISO_31 = [
	20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1000, 1250, 1600, 2000, 2500,
	3150, 4000, 5000, 6300, 8000, 10000, 12500, 16000, 20000
];

/** Q of a peak filter whose bandwidth is `oct` octaves. */
export const qFromOctaves = (oct: number) => Math.sqrt(Math.pow(2, oct)) / (Math.pow(2, oct) - 1);

export function graphicBands(mode: EqMode): EqBand[] {
	const [freqs, oct] = mode === 'graphic10' ? [ISO_10, 1] : mode === 'graphic15' ? [ISO_15, 2 / 3] : mode === 'graphic31' ? [ISO_31, 1 / 3] : [[], 1];
	const q = qFromOctaves(oct as number);
	return (freqs as number[]).map((f) => ({ on: true, type: 'peak' as const, f, g: 0, q }));
}

// Same centers as `EQ_BANDS` in crates/player/src/lib.rs (the old filter was `equalizer=f:t=o:w=1:g`, 1 octave).
export const LEGACY_FREQS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

/** Old 10-number EQ (dB per LEGACY_FREQS) as a graphic10 state; gains kept (clamped). */
export function legacyToState(bands10: number[]): EqState {
	const q = qFromOctaves(1);
	const bands = LEGACY_FREQS.map((f, i) => clampBand({ on: true, type: 'peak', f, g: bands10?.[i], q }));
	return { on: bands.some((b) => b.g !== 0), preamp: 0, out: 0, mode: 'graphic10', bands };
}

export const fmtFreq = (f: number) => (!Number.isFinite(f) ? '–' : f >= 1000 ? `${+(f / 1000).toFixed(f >= 10000 ? 1 : 2)} kHz` : `${+f.toFixed(1)} Hz`);
/** A gain as every control writes it: `+0.8`, `−1.3`, `0.0`. */
export const signedDb = (db: number) => {
	const v = Math.round(db * 10) / 10 || 0;
	return `${v > 0 ? '+' : v < 0 ? '−' : ''}${Math.abs(v).toFixed(1)}`;
};
export const fmtDb = (db: number) => (!Number.isFinite(db) ? '–' : `${signedDb(db)} dB`);
/** What someone typed into a gain box: a comma, a `+` or a real minus sign are all fine. */
export const typedNumber = (text: string) => Number.parseFloat(text.replace('−', '-').replace(',', '.'));
