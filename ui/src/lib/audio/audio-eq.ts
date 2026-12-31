// Pure logic of the Audio page (no DOM, no Svelte): changing bands without the sound jumping, the
// analyzer's scale and peak ballistics, and the throttle on the way to the player.
import { ISO_31, biquad, clampBand, responseDb, type EqBand, type EqState } from './eq-curve.ts';

const FS = 48000;

/** dB of the enabled bands alone (no preamp, no bypass) at `freqs`. */
function bandsDb(bands: EqBand[], freqs: number[]): number[] {
	const db = new Array<number>(freqs.length).fill(0);
	for (const b of bands) {
		if (!b.on) continue;
		responseDb(biquad(b.type, FS, b.f, b.g, b.q), FS, freqs).forEach((v, i) => (db[i] += v));
	}
	return db;
}

/**
 * `targets`' centres with gains fitted so the response there matches the curve of `source`:
 * neighbouring peaks add up, so copying the curve's value into each gain would make it louder.
 */
export function fitBands(source: EqBand[], targets: EqBand[]): EqBand[] {
	const freqs = targets.map((b) => b.f);
	const target = bandsDb(source, freqs);
	const bands = targets.map((b, i) => clampBand({ ...b, g: target[i] }));
	// ponytail: damped fixed-point iteration, not a least-squares solve; 40 rounds of 32 bands is
	// ~40k points, once per click.
	for (let round = 0; round < 40; round++) {
		const now = bandsDb(bands, freqs);
		for (const [i, b] of bands.entries()) bands[i] = clampBand({ ...b, g: b.g + (target[i] - now[i]) * 0.6 });
	}
	return bands.map((b) => ({ ...b, g: Math.round(b.g * 10) / 10 + 0 }));
}

export const FLOOR_DBFS = -90;
/** Analyzer level (dBFS, -90..0) as a height 0..1. */
export const level01 = (db: number, floor = FLOOR_DBFS) => (Number.isFinite(db) ? Math.min(1, Math.max(0, 1 - db / floor)) : 0);
/** The analyzer sends 31 or 120 levels (`bandFreqs` in viz.ts); anything else is not drawn. */
export const isSpectrum = (levels: number[]) => levels.length === ISO_31.length || levels.length === 120;

export type Peaks = { db: number[]; since: number[]; at: number };
export const noPeaks = (): Peaks => ({ db: [], since: [], at: 0 });
export const PEAK_HOLD_MS = 1000;
export const PEAK_FALL_DB_S = 20;

/** Peak hold: a new maximum stays for 1 s, then falls 20 dB/s, never below the live level. */
export function stepPeaks(p: Peaks, levels: number[], now: number): Peaks {
	const db: number[] = [];
	const since: number[] = [];
	for (const [i, raw] of levels.entries()) {
		const v = Number.isFinite(raw) ? Math.max(FLOOR_DBFS, raw) : FLOOR_DBFS;
		const peak = p.db[i] ?? FLOOR_DBFS;
		if (v >= peak) {
			db.push(v);
			since.push(now);
			continue;
		}
		// Only the part of this step that lies past the hold falls.
		const falling = Math.max(0, now - Math.max(p.at, p.since[i] + PEAK_HOLD_MS));
		db.push(Math.max(v, peak - (falling / 1000) * PEAK_FALL_DB_S));
		since.push(p.since[i]);
	}
	return { db, since, at: now };
}

export type Throttled = (() => void) & { cancel: () => void };

/** Run `fn` at once, then at most every `ms`; a call made in between always gets a trailing run.
 *  `.cancel()` drops any pending trailing call so a replacement cannot be overwritten by an older drag. */
export function throttleLatest(fn: () => void, ms: number): Throttled {
	let timer: ReturnType<typeof setTimeout> | undefined;
	let waiting = false;
	const run = () => {
		if (timer !== undefined) {
			waiting = true;
			return;
		}
		timer = setTimeout(() => {
			timer = undefined;
			if (waiting) {
				waiting = false;
				run();
			}
		}, ms);
		fn();
	};
	const cancel = () => {
		clearTimeout(timer);
		timer = undefined;
		waiting = false;
	};
	return Object.assign(run, { cancel });
}

/** Whether two states sound and look the same (which preset is showing). */
export function sameEq(a: EqState, b: EqState): boolean {
	const near = (x: number, y: number) => Math.abs(x - y) < 0.005;
	return (
		a.mode === b.mode &&
		near(a.preamp, b.preamp) &&
		near(a.out, b.out) &&
		a.bands.length === b.bands.length &&
		a.bands.every((x, i) => {
			const y = b.bands[i];
			return (
				x.on === y.on &&
				!!x.mute === !!y.mute &&
				!!x.solo === !!y.solo &&
				x.type === y.type &&
				near(x.f, y.f) &&
				near(x.g, y.g) &&
				near(x.q, y.q)
			);
		})
	);
}