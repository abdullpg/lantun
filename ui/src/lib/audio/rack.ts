// Pure logic of the effects rack (no DOM, no Svelte). Ranges and defaults mirror the clamps in
// crates/player/src/rack.rs and eq.rs.
import type { EqPreset, Rack, RackModule } from '../api';
import { fitBands, sameEq } from './audio-eq.ts';
import { EQ_LIMITS, clampBand, graphicBands, qFromOctaves, type EqBand, type EqMode, type EqState } from './eq-curve.ts';

export type Kind = RackModule['kind'];
export type EqParams = EqState & { balance: number };
export type EqModule = RackModule & { kind: 'equalizer'; params: EqParams };

/** Every kind, grouped as the "add effect" menu shows them. */
export const KIND_GROUPS: { key: 'tone' | 'dynamics' | 'space' | 'enhance'; kinds: Kind[] }[] = [
	{ key: 'tone', kinds: ['equalizer', 'bass', 'treble', 'highpass', 'lowpass'] },
	{ key: 'dynamics', kinds: ['compressor', 'multiband', 'limiter', 'clipper', 'multiclipper', 'gate', 'autogain', 'deesser'] },
	{ key: 'space', kinds: ['room', 'echo', 'stereo', 'crossfeed'] },
	{ key: 'enhance', kinds: ['bassenhancer', 'exciter', 'crystalizer'] }
];
export const KINDS: Kind[] = KIND_GROUPS.flatMap((g) => g.kinds);
/** The same as `MAX_MODULES` in rack.rs. */
export const MAX_MODULES = 24;
/** Their filters take no live commands: every change rebuilds the graph, so send those less often. */
export const REBUILDS: Kind[] = ['deesser', 'echo', 'room', 'multiband', 'clipper', 'multiclipper'];

/** One numeric control. `scale` is shown = stored × scale; `log` spreads the slider by ratio. */
export type Param = { key: string; label: string; unit: string; min: number; max: number; step: number; def: number; scale?: number; log?: boolean; section?: string; bar?: boolean; toggle?: boolean };

const shelf = (freq: number, lo: number, hi: number): Param[] => [
	{ key: 'gain', label: 'gain', unit: 'dB', min: -24, max: 24, step: 0.1, def: 0 },
	{ key: 'freq', label: 'frequency', unit: 'Hz', min: lo, max: hi, step: 1, def: freq, log: true },
	{ key: 'q', label: 'q', unit: '', min: 0.1, max: 4, step: 0.01, def: Math.SQRT1_2 }
];

const pass = (freq: number, lo: number, hi: number): Param[] => [
	{ key: 'freq', label: 'frequency', unit: 'Hz', min: lo, max: hi, step: 1, def: freq, log: true },
	{ key: 'q', label: 'q', unit: '', min: 0.1, max: 4, step: 0.001, def: 0.707 }
];
const percent = (key: string, label: string, def: number): Param => ({ key, label, unit: '%', min: 0, max: 1, step: 0.01, def, scale: 100 });

export const BALANCE: Param = { key: 'balance', label: 'balance', unit: '%', min: -1, max: 1, step: 0.01, def: 0, scale: 100 };

const level = (key: string, def: number): Param => ({ ...percent(key, key, def), section: 'levels', bar: true });
const hertz = (key: string, label: string, section: string, def: number, min: number, max: number): Param => ({ key, label, unit: 'Hz', min, max, step: 1, def, section, log: min > 0 });

export const BANDS = ['low', 'mid', 'high'] as const;
export type BandName = (typeof BANDS)[number];

/** A band's Solo, Mute and Bypass, 0 or 1: the page draws them as buttons, not dials. */
const switches = (name: BandName): Param[] =>
	['solo', 'mute', 'bypass'].map((key) => ({ key: `${name}_${key}`, label: key, unit: '', min: 0, max: 1, step: 1, def: 0, section: name, toggle: true }));

/** One band of the multiband compressor (`CompBand` in rack.rs); it ends at `upto` Hz. */
export type CompBand = {
	upto: number;
	threshold: number;
	ratio: number;
	knee: number;
	attack: number;
	release: number;
	gain: number;
	mix: number;
	upward: number;
	solo: number;
	mute: number;
	bypass: number;
};
export const COMP_BANDS = { min: 2, max: 8 } as const;
export const COMP_PARAMS: (Param & { key: keyof CompBand })[] = [
	{ key: 'threshold', label: 'threshold', unit: 'dB', min: -60, max: 0, step: 0.1, def: -18 },
	{ key: 'ratio', label: 'ratio', unit: ': 1', min: 1, max: 10, step: 0.1, def: 2 },
	{ key: 'knee', label: 'knee', unit: 'dB', min: 0, max: 18, step: 0.1, def: 9 },
	{ key: 'attack', label: 'attack', unit: 'ms', min: 0.01, max: 2000, step: 0.01, def: 20, log: true },
	{ key: 'release', label: 'release', unit: 'ms', min: 0.01, max: 9000, step: 0.01, def: 250, log: true },
	{ key: 'gain', label: 'makeup', unit: 'dB', min: 0, max: 24, step: 0.1, def: 0 },
	{ key: 'mix', label: 'mix', unit: '%', min: 0, max: 1, step: 0.01, def: 1, scale: 100 }
];
const compBand = (upto: number, attack = 20, release = 250): CompBand => ({
	...(Object.fromEntries(COMP_PARAMS.map((p) => [p.key, p.def])) as CompBand),
	upto,
	attack,
	release,
	upward: 0,
	solo: 0,
	mute: 0,
	bypass: 0
});
export const compBands = (): CompBand[] => [compBand(150), compBand(2500, 10, 150), compBand(20000, 5, 100)];
/** Whether the band at `at` is wide enough to split without collapsing its neighbours' slider bounds. */
export function canSplitBand(bands: CompBand[], at: number): boolean {
	const b = bands[at];
	if (!b || bands.length >= COMP_BANDS.max) return false;
	const from = at ? bands[at - 1].upto : 20;
	return b.upto >= Math.ceil(from * 1.35);
}
/** The band at `at` cut in two where its range's middle is, by ratio; both keep its settings. */
export function splitBand(bands: CompBand[], at: number): CompBand[] {
	if (!canSplitBand(bands, at)) return bands;
	const b = bands[at];
	const from = at ? bands[at - 1].upto : 20;
	return bands.toSpliced(at, 1, { ...b, upto: Math.round(Math.sqrt(from * b.upto)) }, { ...b });
}
/** Without the band at `at`; its range goes to the one above, or below for the last. */
export function joinBand(bands: CompBand[], at: number): CompBand[] {
	if (bands.length <= COMP_BANDS.min) return bands;
	const rest = bands.toSpliced(at, 1);
	rest[rest.length - 1] = { ...rest[rest.length - 1], upto: 20000 };
	return rest;
}

/** One clipper of the multiband clipper. */
const clip = (name: BandName): Param[] => [
	{ key: `${name}_threshold`, label: 'threshold', unit: 'dB', min: -24, max: 0, step: 0.1, def: -3, section: name },
	{ key: `${name}_gain`, label: 'output', unit: 'dB', min: -12, max: 12, step: 0.1, def: 0, section: name },
	...switches(name)
];
const crossover = (): Param[] => [
	hertz('split_low', 'split_low', 'crossover', 150, 40, 800),
	hertz('split_high', 'split_high', 'crossover', 2500, 1000, 12000)
];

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
	stereo: [{ key: 'width', label: 'width', unit: '%', min: 0.015625, max: 3, step: 0.01, def: 1, scale: 100 }, BALANCE],
	highpass: pass(30, 10, 2000),
	lowpass: pass(16000, 200, 20000),
	gate: [
		{ key: 'threshold', label: 'threshold', unit: 'dB', min: -80, max: 0, step: 0.1, def: -50 },
		{ key: 'ratio', label: 'ratio', unit: ': 1', min: 1, max: 20, step: 0.1, def: 4 },
		{ key: 'range', label: 'reduction', unit: 'dB', min: -60, max: 0, step: 0.1, def: -24 },
		{ key: 'attack', label: 'attack', unit: 'ms', min: 0.01, max: 2000, step: 0.01, def: 5, log: true },
		{ key: 'release', label: 'release', unit: 'ms', min: 0.01, max: 9000, step: 0.01, def: 150, log: true }
	],
	deesser: [
		percent('intensity', 'intensity', 0.4),
		percent('max', 'max_cut', 0.5),
		percent('freq', 'sibilance', 0.5)
	],
	exciter: [
		{ key: 'amount', label: 'amount', unit: '', min: 0, max: 10, step: 0.1, def: 1 },
		{ key: 'drive', label: 'harmonics', unit: '', min: 0.1, max: 10, step: 0.1, def: 8.5 },
		{ key: 'blend', label: 'blend', unit: '', min: -10, max: 10, step: 0.1, def: 0 },
		{ key: 'freq', label: 'frequency', unit: 'Hz', min: 2000, max: 12000, step: 1, def: 7500, log: true }
	],
	bassenhancer: [
		{ key: 'boost', label: 'boost', unit: '×', min: 1, max: 12, step: 0.1, def: 2 },
		{ key: 'cutoff', label: 'cutoff', unit: 'Hz', min: 50, max: 900, step: 1, def: 100, log: true },
		percent('mix', 'mix', 0.5)
	],
	crystalizer: [{ key: 'intensity', label: 'intensity', unit: '', min: 0, max: 10, step: 0.1, def: 2 }],
	autogain: [
		{ key: 'maxgain', label: 'max_gain', unit: 'dB', min: 0, max: 30, step: 0.1, def: 12 },
		{ key: 'peak', label: 'peak', unit: 'dB', min: -12, max: 0, step: 0.1, def: -1 },
		{ key: 'compress', label: 'compress', unit: '', min: 0, max: 30, step: 0.1, def: 0 }
	],
	crossfeed: [percent('strength', 'intensity', 0.3), percent('range', 'soundstage', 0.5)],
	echo: [
		{ key: 'delay', label: 'delay', unit: 'ms', min: 10, max: 1000, step: 1, def: 250 },
		{ key: 'level', label: 'level', unit: '%', min: 0.01, max: 0.9, step: 0.01, def: 0.35, scale: 100 },
		{ key: 'repeats', label: 'repeats', unit: '×', min: 1, max: 4, step: 1, def: 2 }
	],
	room: [
		level('dry', 0.8),
		level('early', 0.1),
		level('send', 0.2),
		level('late', 0.2),
		{ key: 'size', label: 'size', unit: 'm', min: 4, max: 60, step: 1, def: 12, section: 'space' },
		{ key: 'width', label: 'width', unit: '%', min: 0, max: 1.5, step: 0.01, def: 1, scale: 100, section: 'space' },
		{ key: 'predelay', label: 'predelay', unit: 'ms', min: 0, max: 100, step: 1, def: 8, section: 'space' },
		{ key: 'decay', label: 'decay', unit: 's', min: 0.1, max: 8, step: 0.1, def: 0.6, log: true, section: 'space' },
		{ ...percent('diffuse', 'diffuse', 0.7), section: 'space' },
		hertz('high_cut', 'high_cut', 'damping', 16000, 1000, 16000),
		hertz('early_damp', 'early_damp', 'damping', 10000, 1000, 16000),
		hertz('late_damp', 'late_damp', 'damping', 9400, 1000, 16000),
		hertz('low_cut', 'low_cut', 'lows', 4, 0, 200),
		{ ...percent('low_boost', 'low_boost', 0.5), section: 'lows' },
		hertz('boost_freq', 'boost_freq', 'lows', 600, 100, 1500)
	],
	// Its bands can be counted, so it has its own list: COMP_PARAMS.
	multiband: [],
	multiclipper: [...crossover(), ...BANDS.flatMap(clip)],
	clipper: [
		{ key: 'threshold', label: 'threshold', unit: 'dB', min: -24, max: 0, step: 0.1, def: -3 },
		{ key: 'output', label: 'output', unit: 'dB', min: -12, max: 12, step: 0.1, def: 0 }
	]
};

/** The parameters in the boxes the page draws them in, in order of first appearance. */
export function sections(params: Param[]): { name: string; params: Param[] }[] {
	const out: { name: string; params: Param[] }[] = [];
	for (const p of params) {
		const name = p.section ?? '';
		const box = out.find((s) => s.name === name);
		if (box) box.params.push(p);
		else out.push({ name, params: [p] });
	}
	return out;
}

// Rooms to start from: [dry, early, send, late, size, width, predelay, decay, diffuse, highCut,
// earlyDamp, lateDamp, lowCut, lowBoost, boostFreq].
const ROOM_KEYS = ['dry', 'early', 'send', 'late', 'size', 'width', 'predelay', 'decay', 'diffuse', 'high_cut', 'early_damp', 'late_damp', 'low_cut', 'low_boost', 'boost_freq'];
const room = (name: string, values: number[]) => ({ name, params: Object.fromEntries(ROOM_KEYS.map((k, i) => [k, values[i]])) });
export const ROOM_PRESETS = [
	room('small_clear', [0.8, 0.1, 0.2, 0.2, 8, 0.9, 4, 0.4, 0.7, 16000, 10000, 9400, 4, 0.5, 600]),
	room('small_dark', [0.8, 0.1, 0.2, 0.2, 8, 0.9, 4, 0.5, 0.7, 9000, 6000, 4000, 4, 0.6, 500]),
	// The values a new room reverb starts with.
	room('medium_clear', [0.8, 0.1, 0.2, 0.2, 12, 1, 8, 0.6, 0.7, 16000, 10000, 9400, 4, 0.5, 600]),
	room('medium_vocal', [0.8, 0.15, 0.2, 0.18, 14, 1, 20, 0.9, 0.8, 12000, 9000, 7000, 120, 0.2, 600]),
	room('large_clear', [0.8, 0.1, 0.25, 0.22, 24, 1.2, 14, 1.4, 0.8, 16000, 10000, 8000, 20, 0.5, 600]),
	room('large_dark', [0.8, 0.1, 0.25, 0.22, 24, 1.2, 14, 1.6, 0.8, 8000, 6000, 3500, 20, 0.7, 500]),
	room('hall', [0.8, 0.12, 0.3, 0.25, 40, 1.3, 25, 2.8, 0.9, 12000, 9000, 6000, 30, 0.6, 500]),
	room('cathedral', [0.75, 0.1, 0.35, 0.3, 60, 1.4, 45, 6, 1, 9000, 7000, 4500, 40, 0.6, 400]),
	room('drum', [0.8, 0.25, 0.1, 0.15, 10, 1, 2, 0.5, 1, 14000, 12000, 8000, 60, 0.3, 400]),
	room('slap', [0.85, 0.4, 0, 0.05, 30, 1, 90, 0.3, 0.1, 10000, 8000, 6000, 100, 0, 600])
];

export const clampTo = (p: Param, v: number) => {
	const lo = Math.min(p.min, p.max);
	const hi = Math.max(p.min, p.max);
	return Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : p.def;
};

/** A slider's position 0..1000 and back. */
export const toPos = (p: Param, v: number) => {
	if (!(p.max > p.min)) return 0;
	const ratio = p.log ? Math.log(clampTo(p, v) / p.min) / Math.log(p.max / p.min) : (clampTo(p, v) - p.min) / (p.max - p.min);
	return Number.isFinite(ratio) ? Math.round(ratio * 1000) : 0;
};
export function fromPos(p: Param, pos: number): number {
	// The ends are exact: a limit need not be a whole number of steps.
	if (pos <= 0) return p.min;
	if (pos >= 1000) return p.max;
	const x = pos / 1000;
	const v = p.log ? p.min * (p.max / p.min) ** x : p.min + x * (p.max - p.min);
	return clampTo(p, +(Math.round(v / p.step) * p.step).toFixed(2));
}

export const flatEq = (): EqParams => ({ on: true, preamp: 0, out: 0, balance: 0, mode: 'graphic10', bands: graphicBands('graphic10') });

export function newModule(kind: Kind, id: string = kind): RackModule {
	const params =
		kind === 'equalizer' ? flatEq() : kind === 'multiband' ? { bands: compBands() } : Object.fromEntries(PARAMS[kind].map((p) => [p.key, p.def]));
	return { id, on: true, kind, params } as RackModule;
}

/** The first free of `kind`, `kind-2`, `kind-3`, … (`number` in rack.rs). */
export function nextId(modules: RackModule[], kind: Kind): string {
	let id: string = kind;
	for (let n = 2; modules.some((m) => m.id === id); n++) id = `${kind}-${n}`;
	return id;
}

/** 1 for `kind`, n for `kind-n`: what tells two of a kind apart on screen. */
export const numberOf = (m: RackModule) => Number(m.id.slice(m.kind.length + 1)) || 1;

/** An equalizer always carries its balance; the module's switch is the one that counts. */
export const normalize = (rack: Rack): Rack => ({
	v: 2,
	loud: rack.loud ?? false,
	modules: rack.modules.map((m) =>
		m.kind === 'equalizer' ? { ...m, params: { ...m.params, balance: m.params.balance ?? 0, on: m.on } } : m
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

/** The equalizer called `id`, else the first one. */
export const isHeadphone = (m: RackModule) => m.kind === 'equalizer' && m.params.headphone != null;

/** The equalizer called `id`, else the first that is not a headphone correction. */
export const equalizerOf = (modules: RackModule[], id?: string) =>
	modules.find((m): m is EqModule => m.kind === 'equalizer' && m.id === id) ??
	modules.find((m): m is EqModule => m.kind === 'equalizer' && !isHeadphone(m));

/** An equalizer of its own for a headphone profile: no bands until one is picked or added. */
export function newHeadphone(id: string): RackModule {
	return { id, on: true, kind: 'equalizer', params: { ...flatEq(), mode: 'parametric', bands: [], headphone: '' } };
}

/** A built-in preset is an equalizer curve for the equalizer `id`: everything else stays. */
export function applyPreset(rack: Rack, p: EqPreset, id?: string): Rack {
	if (!p.builtin) return normalize({ v: 2, loud: rack.loud, modules: structuredClone(p.modules) });
	const eq = p.modules.find((m) => m.kind === 'equalizer');
	if (!eq) return rack;
	const next = { ...structuredClone(eq), on: true };
	const old = equalizerOf(rack.modules, id);
	const modules = old ? rack.modules.map((m) => (m === old ? { ...next, id: old.id } : m)) : [next, ...rack.modules];
	return normalize({ v: 2, loud: rack.loud, modules });
}

const near = (a: number, b: number) => Math.abs(a - b) < 0.005;
function sameModule(a: RackModule, b: RackModule): boolean {
	if (a.kind !== b.kind || a.on !== b.on) return false;
	if (a.kind === 'equalizer') {
		const x = a.params;
		const y = b.params as typeof x;
		return sameEq(x, y) && near(x.balance ?? 0, y.balance ?? 0);
	}
	if (a.kind === 'multiband') {
		const y = (b.params as typeof a.params).bands;
		return a.params.bands.length === y.length && a.params.bands.every((x, i) => Object.entries(x).every(([k, v]) => near(v, y[i][k as keyof CompBand])));
	}
	const x = a.params as Record<string, number>;
	const y = b.params as Record<string, number>;
	const keys = Object.keys(x);
	return keys.length === Object.keys(y).length && keys.every((k) => k in y && near(x[k], y[k]));
}

export function matchesPreset(rack: Rack, p: EqPreset, id?: string): boolean {
	if (p.builtin) {
		const mine = equalizerOf(rack.modules, id);
		const theirs = p.modules.find((m) => m.kind === 'equalizer');
		return !!mine && !!theirs && sameModule(mine, { ...theirs, on: true });
	}
	return rack.modules.length === p.modules.length && rack.modules.every((m, i) => sameModule(m, p.modules[i]));
}