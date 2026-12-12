/** A line with nothing to sing: empty, or only the note glyphs providers put there. */
export const isGap = (text: string): boolean => /^[\s♪♫♬♩🎵🎶]*$/u.test(text);

/** How far into the break `pos` is, 0 to 1. */
export const gapProgress = (from: number, to: number, pos: number): number =>
	to > from ? Math.min(1, Math.max(0, (pos - from) / (to - from))) : 1;

/** How full dot `k` of three is: they fill one after another over the break. */
export const dotFill = (progress: number, k: number): number =>
	Math.min(1, Math.max(0, progress * 3 - k));

/** The dots collapse this long before the next line. */
export const GAP_LEAVE_MS = 500;

/** One breath in seconds: about 2.6 s, stretched so a whole number of them fits the break. */
export const breathSecs = (ms: number): number =>
	ms > 0 ? ms / Math.max(1, Math.round(ms / 2600)) / 1000 : 2.6;
