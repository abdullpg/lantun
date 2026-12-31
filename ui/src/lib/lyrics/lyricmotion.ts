// How a synced lyric moves, shared by the lyrics view and the line under the now-playing cover.
// The numbers are Better Lyrics' defaults (@braccato/core, MIT), which is the feel this aims at.
// Only the word being sung is rewritten per frame, and only its sweep. A held note's halo and crest
// are classes its letters take once (`.lyric-halo`, `.lyric-held` in layout.css).
import type { LyricWord } from '../api';

type Timed = Pick<LyricWord, 'start_ms' | 'end_ms'>;

/** A line's words, split on whitespace. */
export function wordsOf(text: string): string[] {
	return text.trim().split(/\s+/).filter(Boolean);
}

/** A word not sung yet, well under the sung colour so the change reads at a glance. Opaque (a
 *  translucent text colour brightens where glyphs overlap, #191). */
const DIM = 'color-mix(in oklab, var(--foreground) 52%, var(--background))';
const LIT = 'var(--foreground)';
const UNSUNG = `background-image:linear-gradient(${DIM},${DIM})`;
const SUNG = `background-image:linear-gradient(${LIT},${LIT})`;

/** How far the singer has got through a word, 0 to 1. */
export function progress(w: Timed, ms: number): number {
	const span = w.end_ms - w.start_ms;
	if (span <= 0) return ms >= w.start_ms ? 1 : 0;
	return Math.min(1, Math.max(0, (ms - w.start_ms) / span));
}

/** The word's inline style, a smooth sweep: a soft edge runs through it with the singer, to a
 *  tenth of a percent so it glides. A word before or after its time gets the same string every
 *  frame, so only the one being sung is rewritten. */
export function sweep(w: Timed, ms: number): string {
	const p = progress(w, ms);
	if (p <= 0) return UNSUNG;
	if (p >= 1) return SUNG;
	// The soft edge is 20% wide and starts off the word, so 0 is all dim and 1 all lit.
	const to = p * 120;
	return `background-image:linear-gradient(90deg,${LIT} ${(to - 20).toFixed(1)}%,${DIM} ${to.toFixed(1)}%)`;
}

/** A held note's letter glows from when it is reached until a moment after the whole note ends,
 *  so the glow builds across the note and lets go of it at once. */
export function glowing(letter: Timed, note: Timed, ms: number): boolean {
	return ms >= letter.start_ms && ms < note.end_ms + 150;
}

/** A held note: long enough that its letters can light and lift one by one. */
const HELD_MS = 1000;
const MAX_LETTERS = 12;
// Scripts whose letters stand alone. Splitting a joined script (Arabic, Devanagari, Thai...) into
// boxes would break its shaping, so those words light whole.
const SEPARABLE = /^[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{M}\p{N}\p{P}]+$/u;
const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/** A held word's letters, each with its share of the word's time, or null for a word that lights
 *  whole. */
export function letters(w: LyricWord): LyricWord[] | null {
	const text = w.text.trimEnd();
	const span = w.end_ms - w.start_ms;
	if (span < HELD_MS || !SEPARABLE.test(text)) return null;
	const parts = Array.from(graphemes.segment(text), (s) => s.segment);
	if (parts.length < 2 || parts.length > MAX_LETTERS) return null;
	return parts.map((text, i) => ({
		text,
		start_ms: w.start_ms + (span * i) / parts.length,
		end_ms: w.start_ms + (span * (i + 1)) / parts.length
	}));
}

/** The lyrics' scroll easing: moves off gently at once, long settle. */
export const SCROLL_EASE = 'cubic-bezier(0.4, 0, 0.2, 1)';

/** The scroll offset that centres what is being sung (`top`, `height` in the scroller's content: one
 *  line, or the span of the two or three lit together) in a `view` tall viewport, a touch above the
 *  true middle where the eye rests. A span too tall for that keeps its newest line whole and
 *  lets the oldest leave over the top. Clamped
 *  to what the content (`content` tall) can scroll, so the opening lines stay at the top. */
export function restingTop(top: number, height: number, view: number, content: number): number {
	const centred = height > view * 0.8 ? top + height - view * 0.9 : top + height / 2 - view * 0.46;
	return Math.max(0, Math.min(content - view, centred));
}

/** How long a line `rel` lines from the one scrolled to takes to get there. The lines ahead of the
 *  motion arrive first, the ones trailing it later the further back they are, so the column moves
 *  with some give instead of as one block. */
export function scrollMs(rel: number, ahead: boolean): number {
	const n = Math.abs(rel);
	if (ahead && n > 0) return 750 + Math.min(n, 6) * 20;
	return 750 + Math.log(n + 2) * 80 + (n + 1) * 20;
}

/** Word timings for a line that only has its own: the span up to the next line (never past it),
 *  shared out by word length. An estimate, so a line-synced lyric lights word by word too. */
export function estimateWords(
	lines: { time_ms?: number; end_time_ms?: number }[],
	index: number,
	text: string
): LyricWord[] {
	const start = lines[index]?.time_ms;
	const raw = text.trim();
	if (start === undefined || !raw || raw === '♪') return [];
	const tokens = wordsOf(raw);
	let next: number | undefined;
	for (let j = index + 1; j < lines.length; j++) {
		const t = lines[j].time_ms;
		if (t !== undefined && t > start) {
			next = t;
			break;
		}
	}
	const own = lines[index].end_time_ms;
	const end =
		own !== undefined && own > start ? Math.min(own, next ?? own) : (next ?? start + 3500);
	const span = Math.max(100, end - start);
	// A long gap after a short line is a pause, not a very slow singer.
	const sung = Math.min(span * 0.88, Math.max(1000, tokens.length * 400));
	const weights = tokens.map((w) => Math.max(2, w.length));
	const total = weights.reduce((a, b) => a + b, 0);
	let cursor = start;
	return tokens.map((token, i) => {
		const word_start = cursor;
		cursor += (weights[i] / total) * sung;
		return {
			text: i < tokens.length - 1 ? `${token} ` : token,
			start_ms: word_start,
			end_ms: cursor
		};
	});
}

/** The clock a lyric view runs between the player's position ticks. */
export type Anchor = { pos: number; at: number; speed: number };

export const clockAt = (a: Anchor, now: number) => a.pos + ((now - a.at) / 1000) * a.speed;

/** Keeps the running anchor unless the player disagrees by 150 ms or more (a seek, a stall, a new
 *  song). Re-basing on every tick passed each tick's jitter on to the sweep, which stuttered. */
export function reanchor(prev: Anchor | undefined, pos: number, now: number, speed: number): Anchor {
	if (prev && prev.speed === speed && Math.abs(clockAt(prev, now) - pos) < 0.15) return prev;
	return { pos, at: now, speed };
}

/** How far through a line's letters the singer is, 0 to 1: what a one-line lyric keeps in view.
 *  Counted by letters, so it moves evenly across long and short words alike. */
export function lineFocus(words: LyricWord[], ms: number): number {
	let total = 0;
	let sung = 0;
	for (const w of words) {
		const n = w.text.length;
		total += n;
		sung += n * progress(w, ms);
	}
	return total ? sung / total : 0;
}

/** How far to slide a line `content` wide inside a `view` wide slot so the point `focus` of the way
 *  along it sits in the middle. Never past either end; a line that fits stays put. */
export function slideBy(focus: number, content: number, view: number): number {
	return content <= view ? 0 : Math.min(content - view, Math.max(0, focus * content - view / 2));
}
