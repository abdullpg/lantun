// The Audio page's analyzer as plain functions (no DOM, no Svelte): its settings, the smooth curve
// through the band levels (31, or 120 at the fine detail), and the drawing.
import { ISO_31 } from './eq-curve.ts';

export const VIZ_STYLES = ['area', 'line', 'mirror', 'bars'] as const;
export const VIZ_COLORS = ['accent', 'text', 'custom'] as const;
export const VIZ_LOWS = [20, 50, 100, 200];
export const VIZ_HIGHS = [5000, 10000, 16000, 20000];
/** dBFS at the bottom of the picture. */
export const VIZ_FLOORS = [-90, -72, -60];

export type VizSettings = {
	style: (typeof VIZ_STYLES)[number];
	/** px */
	height: number;
	/** 0 (immediate) .. 1 (slow fall) */
	smooth: number;
	peaks: boolean;
	color: (typeof VIZ_COLORS)[number];
	custom: string;
	lo: number;
	hi: number;
	floor: number;
	/** dB lines behind the picture. */
	grid: boolean;
	/** Opacity of the area under the line, and of the bars. */
	fill: number;
};

export const VIZ_DEFAULT: VizSettings = { style: 'area', height: 88, smooth: 0.35, peaks: true, color: 'accent', custom: '#4f9cf9', lo: 20, hi: 20000, floor: -90, grid: true, fill: 0.18 };
export const VIZ_HEIGHT = { min: 64, max: 240 };

/** Saved settings, each field falling back on its own. */
export function readViz(json: string | null): VizSettings {
	let s: Partial<VizSettings> = {};
	try {
		s = JSON.parse(json ?? '{}') ?? {};
	} catch {
		// Unreadable: the defaults.
	}
	const pick = <T,>(list: readonly T[], v: unknown, d: T) => (list.includes(v as T) ? (v as T) : d);
	const num = (v: unknown, lo: number, hi: number, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);
	return {
		style: pick(VIZ_STYLES, s.style, VIZ_DEFAULT.style),
		height: num(s.height, VIZ_HEIGHT.min, VIZ_HEIGHT.max, VIZ_DEFAULT.height),
		smooth: num(s.smooth, 0, 1, VIZ_DEFAULT.smooth),
		peaks: typeof s.peaks === 'boolean' ? s.peaks : VIZ_DEFAULT.peaks,
		color: pick(VIZ_COLORS, s.color, VIZ_DEFAULT.color),
		custom: /^#[0-9a-f]{6}$/i.test(s.custom ?? '') ? s.custom! : VIZ_DEFAULT.custom,
		lo: pick(VIZ_LOWS, s.lo, VIZ_DEFAULT.lo),
		hi: pick(VIZ_HIGHS, s.hi, VIZ_DEFAULT.hi),
		floor: pick(VIZ_FLOORS, s.floor, VIZ_DEFAULT.floor),
		grid: typeof s.grid === 'boolean' ? s.grid : VIZ_DEFAULT.grid,
		fill: num(s.fill, 0, 1, VIZ_DEFAULT.fill)
	};
}

/** The centres the feed's `n` levels belong to (`viz_bands` in crates/player/src/lib.rs). */
export const bandFreqs = (n: number): number[] => (n === ISO_31.length ? ISO_31 : Array.from({ length: n }, (_, i) => 20 * 1000 ** (i / (n - 1))));

/** Mean dB of the bands centred in `lo`..`hi`. */
export function meanBetween(db: number[], lo: number, hi: number): number {
	const inside = bandFreqs(db.length).flatMap((f, i) => (f >= lo && f <= hi ? [db[i]] : []));
	return inside.length ? inside.reduce((a, b) => a + b, 0) / inside.length : -90;
}

/** Axis labels as EasyEffects spaces them: each one and a half times the last. */
export function axisTicks(lo: number, hi: number): number[] {
	const out: number[] = [];
	for (let f = lo; f <= hi; f *= 1.5005) out.push(f);
	return out;
}

/** Where `f` sits in `lo`..`hi`, 0..1 by ratio. */
export const posOf = (f: number, lo: number, hi: number) => Math.log(f / lo) / Math.log(hi / lo);

/**
 * `n` points from `lo` to `hi` through the band values (0..1), as a monotone cubic (Fritsch-Carlson)
 * over log frequency: smooth, and never past the two bands it lies between.
 */
export function resample(values: ArrayLike<number>, n: number, lo: number, hi: number): number[] {
	const xs = bandFreqs(values.length).map(Math.log);
	const k = xs.length;
	const d = Array.from({ length: k - 1 }, (_, i) => ((values[i + 1] ?? 0) - (values[i] ?? 0)) / (xs[i + 1] - xs[i]));
	const m = xs.map((_, i) => {
		if (i === 0) return d[0];
		if (i === k - 1) return d[k - 2];
		if (d[i - 1] * d[i] <= 0) return 0;
		// The harmonic mean keeps every segment monotone.
		return 2 / (1 / d[i - 1] + 1 / d[i]);
	});
	let i = 0;
	// Where bands are denser than points, a point shows the loudest of its own, so no peak is lost.
	const half = Math.log(hi / lo) / (n - 1) / 2;
	let next = 0;
	return Array.from({ length: n }, (_, j) => {
		const x = Math.log(lo) + (Math.log(hi / lo) * j) / (n - 1);
		let top = 0;
		while (next < k && xs[next] < x - half) next++;
		while (next < k && xs[next] < x + half) top = Math.max(top, values[next++] ?? 0);
		while (i < k - 2 && x > xs[i + 1]) i++;
		const h = xs[i + 1] - xs[i];
		const t = Math.min(1, Math.max(0, (x - xs[i]) / h));
		const t2 = t * t;
		const t3 = t2 * t;
		const y =
			(2 * t3 - 3 * t2 + 1) * (values[i] ?? 0) + (t3 - 2 * t2 + t) * h * m[i] + (-2 * t3 + 3 * t2) * (values[i + 1] ?? 0) + (t3 - t2) * h * m[i + 1];
		return Math.min(1, Math.max(0, y, top));
	});
}

/** The level of the signal between `lo` and `hi` Hz, dBFS: the power of the feed's bands in there
 *  summed, or the nearest band's when the range is narrower than the feed. */
export function bandLevel(db: number[], lo: number, hi: number): number {
	const freqs = bandFreqs(db.length);
	let power = 0;
	for (let i = 0; i < freqs.length; i++) if (freqs[i] >= lo && freqs[i] < hi) power += 10 ** (db[i] / 10);
	if (!power) {
		const mid = Math.sqrt(lo * hi);
		const near = freqs.reduce((best, f, i) => (Math.abs(Math.log(f / mid)) < Math.abs(Math.log(freqs[best] / mid)) ? i : best), 0);
		return db[near] ?? -90;
	}
	return Math.min(0, Math.max(-90, 10 * Math.log10(power)));
}

/** The island's resting line: `bars` heights 0..1, bass to treble. Treble is quieter in any mix, so
 *  it is lifted. Silence and pause are all zero. */
export function lineLevels(db: number[], bars = 11): number[] {
	const edge = (k: number) => 40 * (12500 / 40) ** (k / bars);
	return Array.from({ length: bars }, (_, k) => Math.max(0, Math.min(1, (bandLevel(db, edge(k), edge(k + 1)) + 1.5 * k + 50) / 38)));
}

/** One ballistics for every set of level bars, so they move as one: `follow(db)` returns heights
 *  0..1 that rise fast and fall at the analyzer's smoothing. Silence is shown at once, since no
 *  further frames follow it. */
export function follower(settings: () => { floor: number; smooth: number }, still = () => false) {
	let values: number[] = [];
	let last = 0;
	return (db: number[], now = performance.now()): number[] => {
		const { floor, smooth } = settings();
		const dt = last ? Math.min(100, now - last) : 33;
		last = now;
		const target = db.map((v) => Math.min(1, Math.max(0, 1 - v / floor)));
		const jump = still() || values.length !== target.length || db.every((v) => v <= -90);
		values = jump ? target : ease(values, target, dt, smooth).values;
		return values;
	};
}

/** The values after `dt` ms of chasing `target`; `moving` is false once they have arrived. */
export function ease(now: number[], target: number[], dt: number, smooth: number): { values: number[]; moving: boolean } {
	const up = 1 - Math.exp(-dt / (10 + 60 * smooth));
	const down = 1 - Math.exp(-dt / (40 + 500 * smooth));
	let moving = false;
	const values = target.map((t, i) => {
		const v = now[i] ?? 0;
		const next = v + (t - v) * (t > v ? up : down);
		if (Math.abs(t - next) < 0.002) return t;
		moving = true;
		return next;
	});
	return { values, moving };
}

type Ctx = Pick<CanvasRenderingContext2D, 'beginPath' | 'moveTo' | 'lineTo' | 'closePath' | 'fill' | 'stroke' | 'fillRect'> & {
	fillStyle: unknown;
	strokeStyle: unknown;
	globalAlpha: number;
	lineWidth: number;
	lineJoin: CanvasLineJoin;
};

/** One frame on a cleared `w`×`h` canvas. `levels` and `peaks` are the bands as heights 0..1;
 *  `px` is one CSS pixel in canvas pixels. */
export function drawViz(ctx: Ctx, w: number, h: number, levels: number[], peaks: number[] | null, s: VizSettings, color: string, px: number) {
	ctx.fillStyle = color;
	ctx.strokeStyle = color;
	ctx.lineWidth = 1.5 * px;
	ctx.lineJoin = 'round';
	if (s.grid) {
		ctx.globalAlpha = 0.14;
		// Every 12 dB under full scale.
		for (let db = -12; db > s.floor; db -= 12) ctx.fillRect(0, Math.round((db / s.floor) * h), w, px);
		ctx.globalAlpha = 1;
	}
	const mirror = s.style === 'mirror';
	const base = mirror ? h / 2 : h;
	const room = (mirror ? h / 2 : h) - px;

	if (s.style === 'bars') {
		const n = Math.max(2, Math.min(96, Math.floor(w / (7 * px))));
		const slot = w / n;
		const bar = Math.max(1, slot - 2 * px);
		const draw = (list: number[], alpha: number, cap: boolean) => {
			ctx.globalAlpha = alpha;
			list.forEach((v, i) => {
				const x = i * slot + px;
				if (!cap) ctx.fillRect(x, h - v * room, bar, v * room);
				else if (v > 0) ctx.fillRect(x, h - v * room - px, bar, 1.5 * px);
			});
		};
		draw(resample(levels, n, s.lo, s.hi), Math.min(1, 0.45 + s.fill), false);
		if (peaks) draw(resample(peaks, n, s.lo, s.hi), 0.9, true);
		ctx.globalAlpha = 1;
		return;
	}

	// A point every 3 px is smoother than the eye and cheap at any width.
	const n = Math.max(2, Math.ceil(w / (3 * px)));
	const trace = (list: number[], sign: 1 | -1, move: boolean) =>
		list.forEach((v, i) => {
			const x = (i / (n - 1)) * w;
			const y = base - sign * v * room;
			if (i === 0 && move) ctx.moveTo(x, y);
			else ctx.lineTo(x, y);
		});
	const line = (list: number[], sign: 1 | -1, alpha: number) => {
		ctx.globalAlpha = alpha;
		ctx.beginPath();
		trace(list, sign, true);
		ctx.stroke();
	};
	const values = resample(levels, n, s.lo, s.hi);
	const sides: (1 | -1)[] = mirror ? [1, -1] : [1];
	if (s.style !== 'line') {
		ctx.globalAlpha = s.fill;
		ctx.beginPath();
		ctx.moveTo(0, base);
		trace(values, 1, false);
		ctx.lineTo(w, base);
		// The mirrored half is walked back right to left.
		if (mirror) for (let i = n - 1; i >= 0; i--) ctx.lineTo((i / (n - 1)) * w, base + values[i] * room);
		ctx.closePath();
		ctx.fill();
	}
	for (const sign of sides) line(values, sign, 1);
	if (peaks) {
		const held = resample(peaks, n, s.lo, s.hi);
		for (const sign of sides) line(held, sign, 0.4);
	}
	ctx.globalAlpha = 1;
}
