// When each piece of a view's entrance plays (`drawer.ts`). No imports: the self-check runs in Node.

/** The panel growing out of its spot. */
export const SLIDE = 560;
/** The panel has all but landed (its curve is past 95% here): the parts start. */
export const LAND = 330;
/** The parts start while it is still growing, so what grows is the view and not an empty box. */
export const PARTS_AT = 130;
/** One part arriving, and the gap between one turn and the next. */
export const PART = 280;
export const STEP = 45;
/** The player view's ground clearing to the rain behind it. */
export const FADE = 200;
/** Closing is the entrance backwards, a little quicker. */
export const CLOSE_RATE = 1.25;

export type Cue = { delay: number; duration: number };

export const partCue = (turn: number): Cue => ({ delay: PARTS_AT + turn * STEP, duration: PART });

/** Every cue padded to one length (`endDelay`). Only then does playing them all backwards mirror
 *  the entrance: a short one would otherwise start leaving as soon as the direction turned. */
export function fit<T extends Cue>(cues: T[]): { total: number; cues: (T & { endDelay: number })[] } {
	const total = Math.max(0, ...cues.map((c) => c.delay + c.duration));
	return { total, cues: cues.map((c) => ({ ...c, endDelay: total - c.delay - c.duration })) };
}
