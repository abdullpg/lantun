// The wave on the played part of the seek line (M3SeekWave.svelte), by the same water as the flood
// in the window (flood.ts): deep water, so each train runs at the speed its own length gives it
// (w² = gk), longer ones faster. A short wave running toward the playhead with peaked crests and flat
// troughs, and a longer, lower swell under it, so crests swell and fade as they pass through each
// other. What is still to be played lies flat.
import { omega } from '../rain/flood.ts';

/** Tallest the wave stands, in px either side of the line. */
export const AMP = 5;
/** Crest to crest, px: the short wave, and the swell under it. */
export const LENGTH = 48;
export const SWELL = 115;
/** Deep water: the bottom is many wavelengths down. */
const DEEP = 1e4;
/** How much sharper the crests are than a sine's. */
const PEAK = 0.22;
/** px over which the wave grows out of each end, so both meet the line. */
const EASE = 10;

/** How fast a crest of this length runs, px a second. */
export const speed = (length: number) => omega((2 * Math.PI) / length, DEEP) / ((2 * Math.PI) / length);

const phase = (x: number, t: number, length: number) => ((2 * Math.PI) / length) * (x - speed(length) * t);

/** Height in -1..1 of the open water at `x` and `t`. */
export function wave(x: number, t: number): number {
	const a = phase(x, t, LENGTH);
	const short = (Math.sin(a) - PEAK * Math.cos(2 * a)) / (1 + PEAK);
	return 0.75 * short + 0.25 * Math.sin(phase(x, t, SWELL));
}

/** `wave` held to the line between `from` and `to`, pinned flat at both ends. */
export function travel(x: number, t: number, from: number, to: number): number {
	const e = Math.max(0, Math.min(1, (x - from) / EASE, (to - x) / EASE));
	return e === 0 ? 0 : e * e * (3 - 2 * e) * wave(x, t);
}
