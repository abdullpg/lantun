// The kinetic lyrics without the page: when each word is sung, which lines are the chorus, and the
// spring everything moves on. Pure, so `core.check.ts` can pin it down.
import type { LyricLine } from '../../api';
import { estimateWords } from '../lyricmotion.ts';
import { groups, voices } from '../lyricvoices.ts';
import { isGap } from '../lyricgap.ts';
import { moodOfLines } from './feel.ts';

/** `held` is a word the singer stays on, known only where the lyrics time their words. */
export type Word = { text: string; row: number; n: number; start: number; end: number; held: boolean };
/** A second voice beside the line on stage: background vocals, a singer over another, or the end of a
 *  held line that the next has already started over. `far` is the other singer of a duet. */
export type Aside = { words: { text: string; start: number; end: number }[]; start: number; end: number; far: boolean };
/** `rows` are the lines that take the stage, one at a time and in order; `at` is each one's index in
 *  the lyrics. Whatever is sung at the same time is in `asides`. Lyrics that don't time their words
 *  are not `timed`: each row is then one entry, the whole line. */
export type Timeline = { words: Word[]; rows: Word[][]; at: number[]; chorus: Set<number>; timed: boolean; asides: Aside[] };

/** A line that starts before the one on stage has begun its last word is sung along with it. */
const TOGETHER = 120;
/** A line still held this long after the next one took the stage stays in sight until it ends. */
const TAIL = 400;

export const STYLES = ['auto', 'sorot', 'bunga', 'strip', 'cd', 'tipo', 'bentuk', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'roda', 'layar', 'putar', 'senja', 'kolase', 'pop', 'editorial', 'paragraf', 'halaman', 'tulisan', 'brat', 'stiker', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'] as const;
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
	const asides: Aside[] = [];
	const sides = voices(lines);
	/** The line on stage before this one; `ends` is when its singing is known to stop, 0 if a guess. */
	let lead: { row: Word[]; ends: number; far: boolean } | undefined;
	lines.forEach((l, i) => {
		if (l.time_ms === undefined || isGap(l.text)) return;
		const real = !!l.words?.length;
		const far = !!sides?.[i].far;
		const joined = (part: NonNullable<LyricLine['words']>) =>
			groups(part)
				.map((g) => ({ text: g.map((w) => w.text).join('').trim(), start: g[0].start_ms, end: g[g.length - 1].end_ms }))
				.filter((w) => w.text);
		// Background vocals would read as part of the lead line: they stand beside it, on their own times.
		let timed = (l.words ?? []).filter((w) => !w.bg);
		const behind = joined((l.words ?? []).filter((w) => w.bg));
		if (timed.length && behind.length) asides.push({ words: behind, start: behind[0].start, end: behind[behind.length - 1].end, far });
		if (!timed.length) timed = l.words ?? [];
		if (!timed.length) timed = estimateWords(lines, i, l.text.trim());
		// Guessed word times drift from the singer: without real ones the line arrives whole. Lines
		// that share a cue all last until the next one.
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

/** Words a second: under `SLOW` there is time to write by hand, over `FAST` only whole lines keep up. */
const SLOW = 1.6;
const FAST = 3.4;
/** Words to a line: a short one needs a style that fills the screen with little, a long one a page. */
const SHORT = 2.5;
const LONG = 8;
/** A word this long breaks the styles that turn or paste words side by side. */
const HUGE = 13;

/** When a writing scene sets down word `k` of what it was just handed: `delay` ms after the call,
 *  taking `lasts` ms. A timed word is written inside its own time (`ms`). An untimed line, `ms` long
 *  and handed over whole, is written through in order over most of it. */
export function writing(texts: string[], k: number, ms: number, timed: boolean): { delay: number; lasts: number } {
	const within = (v: number, low: number, high: number) => Math.max(low, Math.min(high, v));
	if (timed) return { delay: 0, lasts: within(ms * 0.85, 80, 1600) };
	const letters = (list: string[]) => list.reduce((n, t) => n + [...t].length, 0);
	const each = within((ms * 0.7) / Math.max(1, letters(texts)), 30, 130);
	return { delay: letters(texts.slice(0, k)) * each, lasts: letters(texts.slice(k, k + 1)) * each };
}

type Look = Exclude<KineticStyle, 'auto'>;

/** The styles that set these lines well, going by how fast they are sung and how they are shaped. */
export function fitting(rows: Word[][], timed: boolean): readonly Look[] {
	return suited(rows, timed).filter((s) => !RETIRED.has(s));
}
/** Still there to be picked by hand, no longer picked by itself: they read as templates. */
const RETIRED: ReadonlySet<Look> = new Set(['lensa', 'ketik', 'bunga']);
function suited(rows: Word[][], timed: boolean): readonly Look[] {
	const words = rows.flat();
	const chars = words.reduce((n, w) => n + w.text.length, 0) / rows.length;
	// A line at a time: only the styles that set whole lines.
	if (!timed) {
		const whole: readonly Look[] = ['editorial', 'layar', 'halaman', 'tulisan', 'cd', 'bunga', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'blok', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'];
		return chars > 60 ? whole : [...whole, 'senja', 'tipo', 'bentuk'];
	}
	// The time each line takes, not the gaps between them.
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

/** A silence this long between two lines ends a section. */
const BREAK = 4000;
/** A look holds at least `LEAST` lines, so it isn't forever changing, and at most `MOST`, so the same
 *  picture never comes round more than that before another takes over. */
const LEAST = 3;
const MOST = 6;
const PAUSE = 1500;

const parts = new WeakMap<Timeline, number[]>();

/** The section each row is in, counted from 0. A passage ends at a break in the singing, at a pause
 *  or where the chorus starts or ends; it is then shared out evenly into sections of `LEAST` to
 *  `MOST` lines (eight lines make four and four, not six and two). */
export function sectionsOf(tl: Timeline): number[] {
	let out = parts.get(tl);
	if (out) return out;
	const starts = [0];
	for (let i = 1; i < tl.rows.length; i++) {
		const before = tl.rows[i - 1];
		const gap = tl.rows[i][0].start - before[before.length - 1].end;
		const turns = tl.chorus.has(i) !== tl.chorus.has(i - 1);
		// A line alone is not a passage, short of a real break.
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

/** The words worth a mark (a pen stroke, a box): at most one in a section, the one the singer stays
 *  on longest. Only lyrics that time their words say which that is, so others get none. */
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

/** Words that ask for a picture, in English and Indonesian, and the looks that show it. */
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

/** The looks asked for by what these lines say, the most often mentioned first. */
export function moodOf(rows: Word[][]): readonly Look[] {
	const said = rows.flat().map((w) => w.text).join(' ').toLowerCase();
	return MOODS.map(([re, looks]) => [said.match(re)?.length ?? 0, looks] as const)
		.filter(([n]) => n)
		.sort((a, b) => b[0] - a[0])
		.flatMap(([, looks]) => looks);
}

/** What the lines' own shape asks for: a word said over and over swarms a printed sheet, a few
 *  words at a time are set tall. */
export function shapeOf(rows: Word[][]): readonly Look[] {
	const count = new Map<string, number>();
	let words = 0;
	for (const w of rows.flat())
		// A line timed as a whole is one "word": its words are counted one by one.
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

/** Words that carry no weight: repeating one is no reason to shout it. */
export const SMALL = /^(the|and|you|that|all|my|to|a|of|in|is|it|me|i|yang|dan|aku|kau|kamu|ini|itu|di|ke)$/;

/** Which word carries the line: the one the singer stays on, else the longest that means something.
 *  `sung` is left out where the words have no times of their own. */
export function peak(texts: string[], sung?: { start: number; end: number }[]): number {
	const score = (text: string, k: number) => {
		const said = text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
		const stay = sung?.length === texts.length ? Math.min(10, (sung[k].end - sung[k].start) / 150) : 0;
		return SMALL.test(said) ? stay / 4 : said.length + stay;
	};
	return texts.reduce((best, t, k) => (score(t, k) > score(texts[best], best) ? k : best), 0);
}

/** A camera held by hand, `t` seconds in: [how far off true sideways in %, roll in degrees]. Sines
 *  that never line up, so it does not read as a loop. No rise and fall: words keep their height. */
export const handheld = (t: number): [number, number] => [
	Math.sin(t * 0.73) * 0.3 + Math.sin(t * 1.31) * 0.16 + Math.sin(t * 2.9) * 0.05,
	Math.sin(t * 0.47) * 0.17 + Math.sin(t * 1.13 + 2) * 0.08
];

/** The shots of `denyut`: a clock face, a wave of type, type round the cover, one word, a word in
 *  pieces, a long line the camera runs along, a circled word, one word over the others. */
export type Shot = 'jam' | 'ombak' | 'orbit' | 'satu' | 'sebar' | 'jalan' | 'lingkar' | 'puncak';
const CLOCK = /^(time|clock|hour|minute|second|forever|tonight|today|tomorrow|yesterday|waktu|jam|detik|menit|selamanya|besok|kemarin)$/;
const VOCAL = /^(o+h*|a+h+|u+h+|h?m+|(la)+|(na)+|yea+h*|wo+h*|ha+|hey|hei)$/;

/** The shot these words ask for; never the one just shown. */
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

/** A song's own shuffle of the looks: the same every time for that song, another for the next. */
function mix(text: string): number {
	let h = 0x811c9dc5;
	for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
	h = Math.imul(h ^ (h >>> 16), 0x85ebca6b);
	return (h ^ (h >>> 13)) >>> 0;
}

/** Loud enough for a chorus. */
const CHORUS: readonly Look[] = ['pop', 'brat', 'denyut', 'stiker', 'blok', 'sorot', 'cetak', 'strip', 'tipo', 'bentuk', 'gugus'];
const CHORUS_LINES: readonly Look[] = ['editorial', 'brat', 'denyut', 'blok', 'gelombang'];
/** The same for a slow song. */
const SOFT_CHORUS: readonly Look[] = ['sorot', 'sinema', 'senja', 'kolase', 'strip', 'angkasa', 'gelombang', 'lorong'];
const SOFT_CHORUS_LINES: readonly Look[] = ['editorial', 'sinema', 'gelombang', 'senja'];
/** Too loud or too playful for a slow song: neon, sticker, swarm, toys, stuck-on flowers, a phone. */
const LOUD: ReadonlySet<Look> = new Set(['pop', 'brat', 'stiker', 'denyut', 'blok', 'cetak', 'balon', 'bentuk', 'tipo', 'lensa', 'ketik', 'bunga', 'layar']);
/** Two looks that read as one picture, a column of the lyrics: showing either counts for both. */
const TWINS: Partial<Record<Look, Look>> = { editorial: 'paragraf', paragraf: 'editorial' };

/** A line with no word times is drawn over a little more than half of its time, so it is not all
 *  there at once and then still. Milliseconds from one of its `count` words to the next. */
export const paced = (count: number, ms: number) => Math.round(Math.min(500, (ms * 0.55) / Math.max(1, count)));

const soft = new WeakMap<Timeline, boolean>();

/** A slow song that is neither happy nor angry: a ballad. */
export function gentle(tl: Timeline): boolean {
	let out = soft.get(tl);
	if (out === undefined) {
		const words = tl.rows.flat().reduce((n, w) => n + w.text.split(/\s+/).filter(Boolean).length, 0);
		const secs = tl.rows.reduce((n, r) => n + (r[r.length - 1].end - r[0].start) / 1000, 0);
		const mood = moodOfLines(tl.rows);
		// shortcut: speed and words only. A line timed as a whole counts its silences too, hence the
		// lower bar; use the audio analysis if a fast song is still taken for a slow one.
		soft.set(tl, (out = secs > 0 && words / secs < (tl.timed ? 2 : 1.2) && mood !== 'senang' && mood !== 'api'));
	}
	return out;
}

/** The style each row gets when set to automatic, one to a section. A chorus section takes a loud
 *  look, the next in turn each time. Every other section takes, of the styles that fit it,
 *  the one its words or their shape ask for (the first time only), else the one gone unseen longest, the unseen
 *  ones in the song's own order; never the one just left. The same song always gets the same plan. */
function plan(tl: Timeline, lap: number): Look[] {
	const kept = plans.get(tl) ?? [];
	plans.set(tl, kept);
	let out = kept[lap];
	if (out) return out;
	const at = sectionsOf(tl);
	const song = tl.words.slice(0, 80).map((w) => w.text).join(' ') + (lap ? ` ${lap}` : '');
	const slow = gentle(tl);
	const loud = slow ? (tl.timed ? SOFT_CHORUS : SOFT_CHORUS_LINES) : tl.timed ? CHORUS : CHORUS_LINES;
	// The hall is a whole room of its own: in automatic it is visited once a song, not rotated back
	// in every few lines. Picked by hand it still stays as long as asked.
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
			// Only one loud look fits and it was just on: any other that fits.
			if (pick === last || (pick === 'lorong' && hall)) pick = suits(tl.rows.slice(from, to)).find((s) => s !== last) ?? pick;
		}
		else {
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

/** Which style draws a row. */
export function lookFor(style: KineticStyle, row: number, tl: Timeline, lap = 0): Look {
	// A line at a time: only the styles that set whole lines.
	const whole: readonly Look[] = ['editorial', 'layar', 'halaman', 'senja', 'tulisan', 'bunga', 'cd', 'tipo', 'bentuk', 'sinema', 'retro', 'gelombang', 'lensa', 'ketik', 'brat', 'stiker', 'blok', 'cetak', 'balon', 'angkasa', 'denyut', 'gugus', 'lorong'];
	if (style !== 'auto') return tl.timed || whole.includes(style) ? style : 'editorial';
	return plan(tl, lap)[row];
}

/** Which screen the `layar` style types into: one for a whole section. */
export const screenOf = (section: number) => (['cari', 'obrolan', 'kunci'] as const)[section % 3];

/** Where a line sits: degrees of tilt, and a sideways shift in % of the stage. Four lines in five
 *  are off level and off centre: an oblique reads as movement, and the eye goes to what did not land
 *  where the last thing did. Small angles only, single words stay as quick to read. */
const POSES = [[-9, -12], [7, 11], [0, 0], [-6, 8], [10, -9], [-11, 10], [8, -11], [0, 0], [5, 12], [-8, -7]] as const;
export const poseOf = (row: number) => POSES[row % POSES.length];

/** A held note drawn out in the word itself, the way it is sung: its last vowel repeated. */
export function drawOut(text: string, extra: number): string {
	// A closing "e", "es" or "ed" is not sung in English ("dates"): the vowel before it is.
	const mute = /[aeiou][^aeiou]+e[sd]?[^a-z]*$/i.test(text) ? text.search(/e[sd]?[^a-z]*$/i) : text.length;
	const at = text.slice(0, mute).search(/[aeiou](?=[^aeiou]*$)/i);
	return at < 0 ? text : text.slice(0, at) + text[at].repeat(extra) + text.slice(at);
}

/** A colour's place on the OKLCH wheel in degrees, or `null` for a grey or anything unreadable. The
 *  stage's palettes are all turned from this one angle. */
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
