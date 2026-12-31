// The kinetic lyrics without the page: when each word is sung, which lines are the chorus, and the
// spring everything moves on. Pure, so `core.check.ts` can pin it down.
import type { LyricLine } from '../../api';
import { estimateWords } from '../lyricmotion.ts';
import { groups, voices } from '../lyricvoices.ts';
import { isGap } from '../lyricgap.ts';
import { moodOfLines } from './feel.ts';

export type Word = { text: string; row: number; n: number; start: number; end: number; held: boolean };
export type Aside = { words: { text: string; start: number; end: number }[]; start: number; end: number; far: boolean };
export type Timeline = { words: Word[]; rows: Word[][]; at: number[]; chorus: Set<number>; timed: boolean; asides: Aside[] };

const TOGETHER = 120;
const TAIL = 400;

export const STYLES = ['auto', 'sorot', 'bunga', 'strip', 'cd', 'tipo', 'bentuk', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'roda', 'layar', 'putar', 'senja', 'kolase', 'pop', 'editorial', 'paragraf', 'halaman', 'tulisan', 'brat', 'stiker', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'] as const;
export type KineticStyle = (typeof STYLES)[number];
export const MODES = ['light', 'std', 'max'] as const;
export type KineticMode = (typeof MODES)[number];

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
	const asides: Aside[] = [];
	const sides = voices(lines);
	let lead: { row: Word[]; ends: number; far: boolean } | undefined;
	lines.forEach((l, i) => {
		if (l.time_ms === undefined || isGap(l.text)) return;
		const real = !!l.words?.length;
		const far = !!sides?.[i].far;
		const joined = (part: NonNullable<LyricLine['words']>) =>
			groups(part)
				.map((g) => ({ text: g.map((w) => w.text).join('').trim(), start: g[0].start_ms, end: g[g.length - 1].end_ms }))
				.filter((w) => w.text);
		let timed = (l.words ?? []).filter((w) => !w.bg);
		const behind = joined((l.words ?? []).filter((w) => w.bg));
		if (timed.length && behind.length) asides.push({ words: behind, start: behind[0].start, end: behind[behind.length - 1].end, far });
		if (!timed.length) timed = l.words ?? [];
		if (!timed.length) timed = estimateWords(lines, i, l.text.trim());
		if (!byWord) {
			const later = lines.find((x) => (x.time_ms ?? 0) > l.time_ms!)?.time_ms;
			timed = [{ text: l.text.trim(), start_ms: l.time_ms, end_ms: l.end_time_ms ?? later ?? l.time_ms + 4000 }];
		}
		const row: Word[] = joined(timed).map((w, n) => ({ ...w, row: rows.length, n, held: real && w.end - w.start > 900 }));
		if (!row.length) return;
		const start = row[0].start;
		const ends = real || l.end_time_ms !== undefined ? row[row.length - 1].end : 0;
		if (lead) {
			if (start < lead.row[lead.row.length - 1].start + TOGETHER) {
				asides.push({ words: row, start, end: row[row.length - 1].end, far });
				return;
			}
			if (lead.ends - start > TAIL) asides.push({ words: lead.row, start, end: lead.ends, far: lead.far });
		}
		lead = { row, ends, far };
		rows.push(row);
		at.push(i);
		words.push(...row);
		said.push(l.text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ''));
	});
	asides.sort((a, b) => a.start - b.start);
	return { words, rows, at, chorus: chorusOf(said), timed: byWord, asides };
}

export function chorusOf(said: string[]): Set<number> {
	const count = new Map<string, number>();
	for (const s of said) count.set(s, (count.get(s) ?? 0) + 1);
	const again = said.map((s) => s.length > 5 && count.get(s)! > 1);
	return new Set(said.map((_, i) => i).filter((i) => again[i] && (again[i - 1] || again[i + 1])));
}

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

const SLOW = 1.6;
const FAST = 3.4;
const SHORT = 2.5;
const LONG = 8;
const HUGE = 13;

export function writing(texts: string[], k: number, ms: number, timed: boolean): { delay: number; lasts: number } {
	const within = (v: number, low: number, high: number) => Math.max(low, Math.min(high, v));
	if (timed) return { delay: 0, lasts: within(ms * 0.85, 80, 1600) };
	const letters = (list: string[]) => list.reduce((n, t) => n + [...t].length, 0);
	const each = within((ms * 0.7) / Math.max(1, letters(texts)), 30, 130);
	return { delay: letters(texts.slice(0, k)) * each, lasts: letters(texts.slice(k, k + 1)) * each };
}

type Look = Exclude<KineticStyle, 'auto'>;

export function fitting(rows: Word[][], timed: boolean): readonly Look[] {
	return suited(rows, timed).filter((s) => !RETIRED.has(s));
}
/** `lensa` sudah dirombak kontras & ambient backlight sehingga kembali aktif di rotasi otomatis. */
const RETIRED: ReadonlySet<Look> = new Set(['ketik', 'bunga']);
function suited(rows: Word[][], timed: boolean): readonly Look[] {
	const words = rows.flat();
	const chars = words.reduce((n, w) => n + w.text.length, 0) / rows.length;
	if (!timed) {
		const whole: readonly Look[] = ['editorial', 'layar', 'halaman', 'tulisan', 'cd', 'bunga', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'blok', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'];
		return chars > 60 ? whole : [...whole, 'senja', 'tipo', 'bentuk'];
	}
	const secs = rows.reduce((n, r) => n + (r[r.length - 1].end - r[0].start) / 1000, 0);
	const speed = secs ? words.length / secs : 0;
	if (speed && speed < SLOW) return ['tulisan', 'senja', 'roda', 'bunga', 'sorot', 'sinema', 'gelombang', 'retro', 'lensa', 'ketik', 'halaman', 'angkasa', 'balon', 'denyut', 'lorong'];
	if (speed > FAST) return ['paragraf', 'layar', 'editorial', 'halaman', 'strip', 'tipo', 'gelombang', 'cd', 'sinema', 'retro', 'lensa', 'blok', 'cetak', 'denyut'];
	const per = words.length / rows.length;
	const huge = words.some((w) => w.text.length >= HUGE);
	return (['roda', 'sorot', 'bunga', 'strip', 'cd', 'tipo', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'bentuk', 'layar', 'putar', 'senja', 'kolase', 'pop', 'editorial', 'paragraf', 'halaman', 'tulisan', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'] as const).filter(
		(s) =>
			!(huge && (s === 'putar' || s === 'kolase')) &&
			!(per > LONG && (s === 'sorot' || s === 'strip' || s === 'tipo' || s === 'putar' || s === 'senja' || s === 'kolase' || s === 'cetak' || s === 'balon')) &&
			!(per <= SHORT && (s === 'cd' || s === 'kolase' || s === 'editorial' || s === 'paragraf' || s === 'halaman'))
	);
}

const BREAK = 4000;
const LEAST = 3;
const MOST = 6;
const PAUSE = 1500;

const parts = new WeakMap<Timeline, number[]>();

export function sectionsOf(tl: Timeline): number[] {
	let out = parts.get(tl);
	if (out) return out;
	const starts = [0];
	for (let i = 1; i < tl.rows.length; i++) {
		const before = tl.rows[i - 1];
		const gap = tl.rows[i][0].start - before[before.length - 1].end;
		const turns = tl.chorus.has(i) !== tl.chorus.has(i - 1);
		if (gap > BREAK || (i - starts[starts.length - 1] >= LEAST && (turns || gap > PAUSE))) starts.push(i);
	}
	out = [];
	let part = 0;
	starts.forEach((from, k) => {
		const lines = (starts[k + 1] ?? tl.rows.length) - from;
		const cuts = Math.ceil(lines / MOST);
		for (let j = 0; j < cuts; j++, part++)
			for (let n = Math.floor(lines / cuts) + (j < lines % cuts ? 1 : 0); n > 0; n--) out!.push(part);
	});
	parts.set(tl, out);
	return out;
}

export function stressed(tl: Timeline): Set<Word> {
	const at = sectionsOf(tl);
	const best = new Map<number, Word>();
	for (const w of tl.words) {
		if (!w.held || w.text.length < 3) continue;
		const top = best.get(at[w.row]);
		if (!top || w.end - w.start > top.end - top.start) best.set(at[w.row], w);
	}
	return new Set(best.values());
}

const MOODS: readonly [RegExp, readonly Look[]][] = [
	[/\b(phone|call(ing|ed)?|text(ing|ed)?|message|telepon|pesan|ponsel)\b/g, ['ketik', 'layar']],
	[/\b(flowers?|roses?|bloom|garden|love|heart|bunga|mawar|taman|cinta|hati|sayang)\b/g, ['bunga', 'balon']],
	[/\b(sea|ocean|waves?|water|river|sky|moon|stars?|night|dream(ing|s)?|laut|ombak|langit|bulan|bintang|malam|mimpi)\b/g, ['gelombang', 'senja', 'angkasa']],
	[/\b(remember|memor(y|ies)|yesterday|old|photo|song|radio|ingat|kenangan|dulu|foto|lagu)\b/g, ['retro', 'cetak', 'kolase']],
	[/\b(write|wrote|letter|paper|page|story|tulis|surat|kertas|cerita)\b/g, ['tulisan', 'halaman']],
	[/\b(time|clock|forever|tonight|waktu|detik|selamanya)\b/g, ['denyut']],
	[/\b(eyes?|see|dreams?|space|universe|mata|lihat|pandang|mimpi|semesta|angkasa)\b/g, ['angkasa']],
	[/\b(lights?|shin(e|ing)|fire|sun|burn(ing)?|cahaya|terang|api|matahari)\b/g, ['sorot', 'sinema']]
];

export function moodOf(rows: Word[][]): readonly Look[] {
	const said = rows.flat().map((w) => w.text).join(' ').toLowerCase();
	return MOODS.map(([re, looks]) => [said.match(re)?.length ?? 0, looks] as const)
		.filter(([n]) => n)
		.sort((a, b) => b[0] - a[0])
		.flatMap(([, looks]) => looks);
}

export function shapeOf(rows: Word[][]): readonly Look[] {
	const count = new Map<string, number>();
	let words = 0;
	for (const w of rows.flat())
		for (const t of w.text.toLowerCase().split(/\s+/)) {
			const bare = t.replace(/[^\p{L}\p{N}]/gu, '');
			if (!bare) continue;
			words++;
			if (bare.length > 2) count.set(bare, (count.get(bare) ?? 0) + 1);
		}
	const most = Math.max(0, ...count.values());
	if (most >= 3 && most * 3 >= words) return ['cetak', 'blok'];
	return words <= rows.length * SHORT ? ['balon', 'angkasa'] : [];
}

export const SMALL = /^(the|and|you|that|all|my|to|a|of|in|is|it|me|i|yang|dan|aku|kau|kamu|ini|itu|di|ke)$/;

export function peak(texts: string[], sung?: { start: number; end: number }[]): number {
	const score = (text: string, k: number) => {
		const said = text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
		const stay = sung?.length === texts.length ? Math.min(10, (sung[k].end - sung[k].start) / 150) : 0;
		return SMALL.test(said) ? stay / 4 : said.length + stay;
	};
	return texts.reduce((best, t, k) => (score(t, k) > score(texts[best], best) ? k : best), 0);
}

export const handheld = (t: number): [number, number] => [
	Math.sin(t * 0.73) * 0.3 + Math.sin(t * 1.31) * 0.16 + Math.sin(t * 2.9) * 0.05,
	Math.sin(t * 0.47) * 0.17 + Math.sin(t * 1.13 + 2) * 0.08
];

export type Shot = 'jam' | 'ombak' | 'orbit' | 'satu' | 'sebar' | 'jalan' | 'lingkar' | 'puncak';
const CLOCK = /^(time|clock|hour|minute|second|forever|tonight|today|tomorrow|yesterday|waktu|jam|detik|menit|selamanya|besok|kemarin)$/;
const VOCAL = /^(o+h*|a+h+|u+h+|h?m+|(la)+|(na)+|yea+h*|wo+h*|ha+|hey|hei)$/;

export function shotOf(texts: string[], row: number, last?: Shot): Shot {
	const words = texts.join(' ').toLowerCase().split(/\s+/).map((t) => t.replace(/[^\p{L}\p{N}]/gu, '')).filter(Boolean);
	const turns: Shot[] = ['lingkar', 'jalan', 'puncak'];
	const rest = [...turns.slice(row % 3), ...turns.slice(0, row % 3)];
	const asked: Shot[] =
		words.filter((w) => VOCAL.test(w)).length * 2 > words.length ? ['orbit']
		: words.some((w) => CLOCK.test(w)) ? ['jam']
		: words.some((w, k) => w.length > 1 && !SMALL.test(w) && words.indexOf(w) !== k) ? ['ombak']
		: words.length <= 2 ? (row % 2 ? ['sebar', 'satu'] : ['satu', 'sebar'])
		: words.length >= 7 ? ['jalan']
		: [];
	return [...asked, ...rest].find((s) => s !== last)!;
}

const plans = new WeakMap<Timeline, Look[][]>();

function mix(text: string): number {
	let h = 0x811c9dc5;
	for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
	h = Math.imul(h ^ (h >>> 16), 0x85ebca6b);
	return (h ^ (h >>> 13)) >>> 0;
}

const CHORUS: readonly Look[] = ['pop', 'brat', 'denyut', 'stiker', 'blok', 'sorot', 'cetak', 'strip', 'tipo', 'bentuk', 'gugus'];
const CHORUS_LINES: readonly Look[] = ['editorial', 'brat', 'denyut', 'blok', 'gelombang'];
const SOFT_CHORUS: readonly Look[] = ['sorot', 'sinema', 'senja', 'kolase', 'strip', 'angkasa', 'gelombang', 'lorong'];
const SOFT_CHORUS_LINES: readonly Look[] = ['editorial', 'sinema', 'gelombang', 'senja'];
const LOUD: ReadonlySet<Look> = new Set(['pop', 'brat', 'stiker', 'denyut', 'blok', 'cetak', 'balon', 'bentuk', 'tipo', 'lensa', 'ketik', 'bunga', 'layar']);
const TWINS: Partial<Record<Look, Look>> = { editorial: 'paragraf', paragraf: 'editorial' };

export const paced = (count: number, ms: number) => Math.round(Math.min(500, (ms * 0.55) / Math.max(1, count)));

const soft = new WeakMap<Timeline, boolean>();

export function gentle(tl: Timeline): boolean {
	let out = soft.get(tl);
	if (out === undefined) {
		const words = tl.rows.flat().reduce((n, w) => n + w.text.split(/\s+/).filter(Boolean).length, 0);
		const secs = tl.rows.reduce((n, r) => n + (r[r.length - 1].end - r[0].start) / 1000, 0);
		const mood = moodOfLines(tl.rows);
		soft.set(tl, (out = secs > 0 && words / secs < (tl.timed ? 2 : 1.2) && mood !== 'senang' && mood !== 'api'));
	}
	return out;
}

function plan(tl: Timeline, lap: number): Look[] {
	const kept = plans.get(tl) ?? [];
	plans.set(tl, kept);
	let out = kept[lap];
	if (out) return out;
	const at = sectionsOf(tl);
	const song = tl.words.slice(0, 80).map((w) => w.text).join(' ') + (lap ? ` ${lap}` : '');
	const slow = gentle(tl);
	const loud = slow ? (tl.timed ? SOFT_CHORUS : SOFT_CHORUS_LINES) : tl.timed ? CHORUS : CHORUS_LINES;
	let hall = false;
	const suits = (rows: Word[][]) => fitting(rows, tl.timed).filter((s) => (!slow || !LOUD.has(s)) && (!hall || s !== 'lorong'));
	let back = mix(song) % loud.length;
	const seen = new Map<Look, number>();
	let last: Look | undefined;
	out = [];
	for (let from = 0, to = 0; from < tl.rows.length; from = to) {
		while (to < tl.rows.length && at[to] === at[from]) to++;
		let pick: Look;
		if (tl.chorus.has(from)) {
			pick = loud[back++ % loud.length];
			if (pick === last || (pick === 'lorong' && hall)) pick = suits(tl.rows.slice(from, to)).find((s) => s !== last) ?? pick;
		} else {
			const rows = tl.rows.slice(from, to);
			const fits = suits(rows);
			const fresh = fits.filter((s) => s !== last).sort((a, b) => mix(a + song) - mix(b + song));
			pick =
				[...shapeOf(rows), ...moodOf(rows)].find((s) => fresh.includes(s) && !seen.has(s)) ??
				(fresh.length ? fresh : fits).reduce((a, b) => ((seen.get(b) ?? -1) < (seen.get(a) ?? -1) ? b : a));
		}
		if (pick === 'lorong') hall = true;
		seen.set(pick, from);
		const twin = TWINS[pick];
		if (twin) seen.set(twin, from);
		last = pick;
		while (out.length < to) out.push(pick);
	}
	kept[lap] = out;
	return out;
}

export function lookFor(style: KineticStyle, row: number, tl: Timeline, lap = 0): Look {
	const whole: readonly Look[] = ['editorial', 'layar', 'halaman', 'senja', 'tulisan', 'bunga', 'cd', 'tipo', 'bentuk', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'brat', 'stiker', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'];
	if (style !== 'auto') return tl.timed || whole.includes(style) ? style : 'editorial';
	return plan(tl, lap)[row];
}

export const screenOf = (section: number) => (['cari', 'obrolan', 'kunci'] as const)[section % 3];

const POSES = [[-9, -12], [7, 11], [0, 0], [-6, 8], [10, -9], [-11, 10], [8, -11], [0, 0], [5, 12], [-8, -7]] as const;
export const poseOf = (row: number) => POSES[row % POSES.length];

export function drawOut(text: string, extra: number): string {
	const mute = /[aeiou][^aeiou]+e[sd]?[^a-z]*$/i.test(text) ? text.search(/e[sd]?[^a-z]*$/i) : text.length;
	const at = text.slice(0, mute).search(/[aeiou](?=[^aeiou]*$)/i);
	return at < 0 ? text : text.slice(0, at) + text[at].repeat(extra) + text.slice(at);
}

export function hueOf(hex: string): number | null {
	const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex);
	if (!m) return null;
	const [r, g, b] = m.slice(1).map((h) => {
		const c = parseInt(h, 16) / 255;
		return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	});
	const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
	const mid = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
	const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
	const x = 1.9779984951 * l - 2.428592205 * mid + 0.4505937099 * s;
	const y = 0.0259040371 * l + 0.7827717662 * mid - 0.808675766 * s;
	return Math.hypot(x, y) < 0.02 ? null : Math.round((Math.atan2(y, x) * 180) / Math.PI + 360) % 360;
}

export const springFor = (ms: number) =>
	ms < 260 ? { k: 420, c: 40 } : ms > 900 ? { k: 90, c: 14 } : { k: 210, c: 19 };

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

	set(to: number) {
		this.x = this.to = this.next = to;
		this.v = this.wait = 0;
	}

	follow(to: number, near: number, delay = 0, first = false) {
		if (first || Math.abs(to - this.x) > near) this.set(to);
		else this.aim(to, delay);
	}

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