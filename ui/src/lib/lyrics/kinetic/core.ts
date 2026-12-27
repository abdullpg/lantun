// The kinetic lyrics without the page: when each word is sung, which lines are the chorus, and the
// spring everything moves on. Pure, so `core.check.ts` can pin it down.
import type { LyricLine } from '../../api';
import { estimateWords } from '../lyricmotion.ts';
import { groups } from '../lyricvoices.ts';
import { isGap } from '../lyricgap.ts';

/** `held` is a word the singer stays on, known only where the lyrics time their words. */
export type Word = { text: string; row: number; n: number; start: number; end: number; held: boolean };
/** `rows` are the sung lines only, breaks left out; `at` is each one's index in the lyrics. Lyrics
 *  that don't time their words are not `timed`: each row is then one entry, the whole line. */
export type Timeline = { words: Word[]; rows: Word[][]; at: number[]; chorus: Set<number>; timed: boolean };

export const STYLES = ['auto', 'terowongan', 'paragraf', 'pop', 'halaman', 'tulisan', 'editorial'] as const;
export type KineticStyle = (typeof STYLES)[number];
export const MODES = ['light', 'std', 'max'] as const;
export type KineticMode = (typeof MODES)[number];

/** Whether the lyrics say when each word is sung, going by most of their lines. */
export function wordTimed(lines: LyricLine[]): boolean {
	const sung = lines.filter((l) => l.time_ms !== undefined && !isGap(l.text));
	return sung.filter((l) => l.words?.length).length * 2 > sung.length;
}

export function timeline(lines: LyricLine[]): Timeline {
	const byWord = wordTimed(lines);
	const words: Word[] = [];
	const rows: Word[][] = [];
	const said: string[] = [];
	const at: number[] = [];
	lines.forEach((l, i) => {
		if (l.time_ms === undefined || isGap(l.text)) return;
		// Background vocals would read as part of the lead line.
		const real = !!l.words?.length;
		let timed = (l.words ?? []).filter((w) => !w.bg);
		if (!timed.length) timed = l.words ?? [];
		if (!timed.length) timed = estimateWords(lines, i, l.text.trim());
		// Guessed word times drift from the singer: without real ones the line arrives whole.
		if (!byWord) timed = [{ text: l.text.trim(), start_ms: l.time_ms, end_ms: l.end_time_ms ?? lines[i + 1]?.time_ms ?? l.time_ms + 4000 }];
		const row: Word[] = [];
		for (const g of groups(timed)) {
			const text = g.map((w) => w.text).join('').trim();
			const [start, end] = [g[0].start_ms, g[g.length - 1].end_ms];
			if (text) row.push({ text, row: rows.length, n: row.length, start, end, held: real && end - start > 900 });
		}
		if (!row.length) return;
		rows.push(row);
		at.push(i);
		words.push(...row);
		said.push(l.text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ''));
	});
	return { words, rows, at, chorus: chorusOf(said), timed: byWord };
}

/** Lines that come back as a block: said more than once, next to another that is too. One line
 *  repeated on its own ("yeah, yeah") is not a chorus. */
export function chorusOf(said: string[]): Set<number> {
	const count = new Map<string, number>();
	for (const s of said) count.set(s, (count.get(s) ?? 0) + 1);
	const again = said.map((s) => s.length > 5 && count.get(s)! > 1);
	return new Set(said.map((_, i) => i).filter((i) => again[i] && (again[i - 1] || again[i + 1])));
}

/** The last word whose time has come, or -1 before the first. Words are in time order. */
export function indexAt(words: Word[], ms: number): number {
	let low = 0;
	let high = words.length;
	while (low < high) {
		const mid = (low + high) >> 1;
		if (words[mid].start <= ms) low = mid + 1;
		else high = mid;
	}
	return low - 1;
}

/** Fewer words a second than this is a line with time to be written out by hand. */
const SLOW = 1.6;

/** Which style draws a row. Picked by the song itself when set to automatic: the chorus pops, a
 *  slow verse is handwritten, the rest take turns. Decided by fours, so it doesn't flicker. */
export function lookFor(style: KineticStyle, row: number, tl: Timeline): Exclude<KineticStyle, 'auto'> {
	if (!tl.timed) {
		// A line at a time: only the styles that set whole lines.
		if (style === 'editorial' || style === 'halaman' || style === 'tulisan') return style;
		if (style !== 'auto' || tl.chorus.has(row)) return 'editorial';
		return (['editorial', 'halaman', 'tulisan'] as const)[Math.floor(row / 4) % 3];
	}
	if (style !== 'auto') return style;
	if (tl.chorus.has(row)) return 'pop';
	const block = Math.floor(row / 4);
	const words = tl.rows.slice(block * 4, block * 4 + 4).flat();
	// Counted from one word's start to the next: how long each is held is a guess on untimed lyrics.
	const secs = words.length > 1 ? (words[words.length - 1].start - words[0].start) / 1000 : 0;
	if (secs && (words.length - 1) / secs < SLOW) return 'tulisan';
	return (['terowongan', 'editorial', 'paragraf', 'halaman'] as const)[block % 4];
}

/** The spring follows the singing: a quick word snaps into place, a held one floats in. */
export const springFor = (ms: number) =>
	ms < 260 ? { k: 420, c: 40 } : ms > 900 ? { k: 90, c: 14 } : { k: 210, c: 19 };

/** A spring stepped by elapsed time, so it moves the same at 30 and 60 frames a second. The default
 *  damping overshoots by a few percent. */
export class Spring {
	x: number;
	k: number;
	c: number;
	to: number;
	v = 0;
	private wait = 0;
	private next: number;

	constructor(x: number, k = 210, c = 19) {
		this.x = this.to = this.next = x;
		this.k = k;
		this.c = c;
	}

	/** Be there, without the trip. */
	set(to: number) {
		this.x = this.to = this.next = to;
		this.v = this.wait = 0;
	}

	/** Head for `to`, after `delay` seconds. A first move, or one longer than `near`, is not travelled:
	 *  a column just built, or a seek, starts at the line being sung instead of running down to it. */
	follow(to: number, near: number, delay = 0, first = false) {
		if (first || Math.abs(to - this.x) > near) this.set(to);
		else this.aim(to, delay);
	}

	/** Head for `to`, after `delay` seconds. */
	aim(to: number, delay = 0) {
		this.next = to;
		this.wait = delay;
		if (!delay) this.to = to;
	}

	step(dt: number): number {
		if (this.wait > 0 && (this.wait -= dt) <= 0) this.to = this.next;
		while (dt > 0) {
			const h = Math.min(dt, 1 / 120);
			this.v += (this.k * (this.to - this.x) - this.c * this.v) * h;
			this.x += this.v * h;
			dt -= h;
		}
		return this.x;
	}
}
