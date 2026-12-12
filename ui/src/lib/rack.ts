// Pure logic of the effects rack (no DOM, no Svelte). Ranges and defaults mirror the clamps in
// crates/player/src/rack.rs and eq.rs.
import type { EqPreset, Rack, RackModule } from './api';
import { fitBands, sameEq } from './audio-eq.ts';
import { EQ_LIMITS, clampBand, graphicBands, qFromOctaves, type EqBand, type EqMode, type EqState } from './eq-curve.ts';

export type Kind = RackModule['kind'];
export type EqParams = EqState & { balance: number };
export type EqModule = RackModule & { kind: 'equalizer'; params: EqParams };

export const KINDS: Kind[] = ['equalizer', 'bass', 'treble', 'compressor', 'limiter', 'stereo'];

/** One numeric control. `scale` is shown = stored × scale; `log` spreads the slider by ratio. */
export type Param = { key: string; label: string; unit: string; min: number; max: number; step: number; def: number; scale?: number; log?: boolean };

const shelf = (freq: number, lo: number, hi: number): Param[] => [
	{ key: 'gain', label: 'gain', unit: 'dB', min: -24, max: 24, step: 0.1, def: 0 },
	{ key: 'freq', label: 'frequency', unit: 'Hz', min: lo, max: hi, step: 1, def: freq, log: true },
	{ key: 'q', label: 'q', unit: '', min: 0.1, max: 4, step: 0.01, def: Math.SQRT1_2 }
];

export const BALANCE: Param = { key: 'balance', label: 'balance', unit: '%', min: -1, max: 1, step: 0.01, def: 0, scale: 100 };

export const PARAMS: Record<Exclude<Kind, 'equalizer'>, Param[]> = {
	bass: shelf(100, 20, 500),
	treble: shelf(8000, 1000, 20000),
	compressor: [
		{ key: 'threshold', label: 'threshold', unit: 'dB', min: -60, max: 0, step: 0.1, def: -18 },
		{ key: 'ratio', label: 'ratio', unit: ': 1', min: 1, max: 10, step: 0.1, def: 2 },
		{ key: 'attack', label: 'attack', unit: 'ms', min: 0.01, max: 2000, step: 0.01, def: 20, log: true },
		{ key: 'release', label: 'release', unit: 'ms', min: 0.01, max: 9000, step: 0.01, def: 250, log: true },
		{ key: 'makeup', label: 'makeup', unit: 'dB', min: 0, max: 36, step: 0.1, def: 0 }
	],
	limiter: [
		{ key: 'ceiling', label: 'ceiling', unit: 'dB', min: -24, max: 0, step: 0.1, def: -1 },
		{ key: 'release', label: 'release', unit: 'ms', min: 1, max: 8000, step: 1, def: 50, log: true }
	],
	stereo: [{ key: 'width', label: 'width', unit: '%', min: 0.015625, max: 3, step: 0.01, def: 1, scale: 100 }, BALANCE]
};

export const clampTo = (p: Param, v: number) => (Number.isFinite(v) ? Math.min(p.max, Math.max(p.min, v)) : p.def);

/** A slider's position 0..1000 and back. */
export const toPos = (p: Param, v: number) =>
	Math.round((p.log ? Math.log(clampTo(p, v) / p.min) / Math.log(p.max / p.min) : (clampTo(p, v) - p.min) / (p.max - p.min)) * 1000);
export function fromPos(p: Param, pos: number): number {
	// The ends are exact: a limit need not be a whole number of steps.
	if (pos <= 0) return p.min;
	if (pos >= 1000) return p.max;
	const x = pos / 1000;
	const v = p.log ? p.min * (p.max / p.min) ** x : p.min + x * (p.max - p.min);
	return clampTo(p, +(Math.round(v / p.step) * p.step).toFixed(2));
}

export const flatEq = (): EqParams => ({ on: true, preamp: 0, out: 0, balance: 0, mode: 'graphic10', bands: graphicBands('graphic10') });

export function newModule(kind: Kind): RackModule {
	const params = kind === 'equalizer' ? flatEq() : Object.fromEntries(PARAMS[kind].map((p) => [p.key, p.def]));
	return { id: kind, on: true, kind, params } as RackModule;
}

/** An equalizer always carries its balance; the module's switch is the one that counts. */
export const normalize = (rack: Rack): Rack => ({
	v: 2,
	loud: rack.loud ?? false,
	modules: rack.modules.map((m) =>
		m.kind === 'equalizer' ? { ...m, id: m.kind, params: { ...m.params, balance: m.params.balance ?? 0, on: m.on } } : { ...m, id: m.kind }
	)
});

export function move<T>(list: T[], from: number, to: number): T[] {
	if (from === to || from < 0 || to < 0 || from >= list.length || to >= list.length) return list;
	const next = list.slice();
	next.splice(to, 0, ...next.splice(from, 1));
	return next;
}

// ---- equalizer bands ----
export const MIN_BANDS = 5;
export const isGraphic = (mode: EqMode) => mode !== 'parametric';
/** The backend knows three graphic names; the band count itself is free. */
const graphicName = (n: number): EqMode => (n <= 12 ? 'graphic10' : n <= 22 ? 'graphic15' : 'graphic31');
const hz = (f: number) => (f < 100 ? Math.round(f * 10) / 10 : Math.round(f));

/** `n` flat peaks at the centres of `n` equal slices of 20 Hz..20 kHz. */
export function logBands(n: number): EqBand[] {
	const span = EQ_LIMITS.fMax / EQ_LIMITS.fMin;
	const q = Math.round(qFromOctaves(Math.log2(span) / n) * 100) / 100;
	return Array.from({ length: n }, (_, i) => ({ on: true, type: 'peak' as const, f: hz(EQ_LIMITS.fMin * span ** ((i + 0.5) / n)), g: 0, q }));
}

const countOf = (n: number, d: number) => (Number.isFinite(n) ? Math.min(EQ_LIMITS.maxBands, Math.max(MIN_BANDS, Math.round(n))) : d);

/** Graphic: new log centres fitted to the old curve. Parametric: keep what is there, fill the gaps. */
export function setBandCount(eq: EqParams, count: number): EqParams {
	const n = countOf(count, eq.bands.length);
	if (isGraphic(eq.mode)) return { ...eq, mode: graphicName(n), bands: fitBands(eq.bands, logBands(n)) };
	const bands = eq.bands.slice(0, n);
	while (bands.length < n) {
		// The middle (by ratio) of the widest empty stretch.
		const edges = [EQ_LIMITS.fMin, ...bands.map((b) => b.f).sort((a, b) => a - b), EQ_LIMITS.fMax];
		let at = 1;
		for (let i = 2; i < edges.length; i++) if (edges[i] / edges[i - 1] > edges[at] / edges[at - 1]) at = i;
		bands.push(clampBand({ f: hz(Math.sqrt(edges[at] * edges[at - 1])) }));
	}
	return { ...eq, bands };
}

export function setEqMode(eq: EqParams, graphic: boolean): EqParams {
	if (graphic === isGraphic(eq.mode)) return eq;
	if (!graphic) return { ...eq, mode: 'parametric' };
	const n = eq.bands.length >= MIN_BANDS ? eq.bands.length : 10;
	return { ...eq, mode: graphicName(n), bands: fitBands(eq.bands, logBands(n)) };
}

export const flatten = (bands: EqBand[]) => bands.map((b) => ({ ...b, g: 0 }));
export const sortBands = (bands: EqBand[]) => bands.slice().sort((a, b) => a.f - b.f);
/** Log-spaced centres and their Q for the bands there are; gains, types and switches stay. */
export function calcFreqs(bands: EqBand[]): EqBand[] {
	const to = logBands(Math.max(1, bands.length));
	return bands.map((b, i) => ({ ...b, f: to[i].f, q: to[i].q }));
}

// ---- presets ----
/** Select value and identity: a user's preset may carry the name of a built-in added later. */
export const presetId = (p: EqPreset) => `${p.builtin ? 'b' : 'u'}:${p.name}`;

/** Each built-in again over 31 bands, fitted to its own 10-band curve so both sound alike. */
export function with31(presets: EqPreset[]): EqPreset[] {
	// Wider than a third-octave graphic's Q 4.3: with that, the curve ripples and strays by up to
	// 3 dB between the centres; with 2, by under 1 dB.
	const centres = graphicBands('graphic31').map((b) => ({ ...b, q: 2 }));
	const wide = presets
		.filter((p) => p.builtin)
		.map((p): EqPreset => {
			const eq = { mode: 'graphic31' as const, bands: fitBands(p.bands, centres) };
			return {
				...p,
				...eq,
				name: `${p.name}_31`,
				modules: p.modules.map((m) => (m.kind === 'equalizer' ? { ...m, params: { ...m.params, ...eq } } : m))
			};
		});
	return [...presets, ...wide];
}

/** A built-in preset is an equalizer curve: the user's other modules stay where they are. */
export function applyPreset(rack: Rack, p: EqPreset): Rack {
	if (!p.builtin) return normalize({ v: 2, loud: rack.loud, modules: structuredClone(p.modules) });
	const eq = p.modules.find((m) => m.kind === 'equalizer');
	if (!eq) return rack;
	const next = { ...structuredClone(eq), on: true };
	const has = rack.modules.some((m) => m.kind === 'equalizer');
	return normalize({ v: 2, loud: rack.loud, modules: has ? rack.modules.map((m) => (m.kind === 'equalizer' ? next : m)) : [next, ...rack.modules] });
}

const near = (a: number, b: number) => Math.abs(a - b) < 0.005;
function sameModule(a: RackModule, b: RackModule): boolean {
	if (a.kind !== b.kind || a.on !== b.on) return false;
	if (a.kind === 'equalizer') {
		const x = a.params;
		const y = b.params as typeof x;
		return sameEq(x, y) && near(x.balance ?? 0, y.balance ?? 0);
	}
	const y = b.params as Record<string, number>;
	return Object.entries(a.params as Record<string, number>).every(([k, v]) => near(v, y[k]));
}

export function matchesPreset(rack: Rack, p: EqPreset): boolean {
	if (p.builtin) {
		const mine = rack.modules.find((m) => m.kind === 'equalizer');
		const theirs = p.modules.find((m) => m.kind === 'equalizer');
		return !!mine && !!theirs && sameModule(mine, { ...theirs, on: true });
	}
	return rack.modules.length === p.modules.length && rack.modules.every((m, i) => sameModule(m, p.modules[i]));
}
