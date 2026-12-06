// The Recap: a look back at one calendar year of the plays counted for the stats page. Rust counts
// (`listening_stats` with an end); this owns the calendar, for the same reason `stats.ts` does.
// Pure, so `recap.check.ts` can pin the edges.
import type { ListeningStats } from './api.ts';
import { DAYPARTS, dayKey, dayparts, type Daypart } from './stats.ts';

/** The year a Recap looks back on: this one in December, the one just ended in January. `null` the
 *  rest of the year, when the stats page shows no way in. */
export function recapYear(now = new Date()): number | null {
	const m = now.getMonth();
	return m === 11 ? now.getFullYear() : m === 0 ? now.getFullYear() - 1 : null;
}

/** localStorage: the last Recap year Home's popup offered (RecapPopup.svelte), or that was opened
 *  from anywhere. Home offers each year's Recap once; the stats banner stays. */
export const RECAP_SEEN_KEY = 'recap_seen';

/** `[since, until)` in unix secs: local midnight on 1 January to the next one. */
export function yearWindow(year: number): [number, number] {
	const at = (y: number) => Math.floor(new Date(y, 0, 1).getTime() / 1000);
	return [at(year), at(year + 1)];
}

const dateOf = (key: string) => {
	const [y, m, d] = key.split('-').map(Number);
	return new Date(y, m - 1, d);
};

/** The longest run of consecutive days in `days` (`[2026-10-17, secs]`, oldest first, only days
 *  with a play), so a streak never reaches outside the year. */
export function longestRun(days: [string, number][]): number {
	let [run, best, last] = [0, 0, null as Date | null];
	for (const [key] of days) {
		const d = dateOf(key);
		// Rounded: a day across a clock change is 23 or 25 hours long.
		run = last && Math.round((d.getTime() - last.getTime()) / 864e5) === 1 ? run + 1 : 1;
		best = Math.max(best, run);
		last = d;
	}
	return best;
}

/** Days with a play the song of the year needs before its slide shows its grid: fewer, and the
 *  grid shows a week's obsession, not a habit. */
export const SONG_DAYS_MIN = 20;

export interface HeatWeek {
	/** Plays per day, Sunday first; `null` outside the range. */
	days: (number | null)[];
	/** The month to name above this column: the one that starts in it. */
	month: Date | null;
}

/** The song of the year's grid, GitHub style: a column per week (Sunday first) from `from` to `to`
 *  (their local days), each cell that day's plays. `days` as Rust sends them, `[2026-10-17, n]`. */
export function heatWeeks(days: [string, number][], from: Date, to: Date): HeatWeek[] {
	const plays = new Map(days);
	const first = new Date(from.getFullYear(), from.getMonth(), from.getDate());
	const last = new Date(to.getFullYear(), to.getMonth(), to.getDate());
	const at = new Date(first.getFullYear(), first.getMonth(), first.getDate() - first.getDay());
	const weeks: HeatWeek[] = [];
	while (at <= last) {
		const week: HeatWeek = { days: [], month: null };
		for (let i = 0; i < 7; i++, at.setDate(at.getDate() + 1)) {
			const inside = at >= first && at <= last;
			week.days.push(inside ? (plays.get(dayKey(at)) ?? 0) : null);
			if (inside && at.getDate() === 1) week.month = new Date(at);
		}
		weeks.push(week);
	}
	// The first column names its month too, unless the next name would sit on top of it.
	if (weeks.length && !weeks[0].month && !weeks.slice(1, 3).some((w) => w.month)) weeks[0].month = first;
	return weeks;
}

/** The day with the most listening; the earlier one on a tie. */
export function biggestDay(days: [string, number][]): { date: Date; secs: number } | null {
	let top: [string, number] | null = null;
	for (const day of days) if (!top || day[1] > top[1]) top = day;
	return top && top[1] > 0 ? { date: dateOf(top[0]), secs: top[1] } : null;
}

/** The part of the day that holds the most listening, with its share of the whole. */
export function persona(hours: number[]): { part: Daypart; from: number; to: number; share: number } | null {
	const parts = dayparts(hours);
	const total = Object.values(parts).reduce((a, b) => a + b, 0);
	if (!total) return null;
	const top = DAYPARTS.reduce((a, b) => (parts[b.key] > parts[a.key] ? b : a));
	return { part: top.key, from: top.from, to: top.to, share: parts[top.key] / total };
}

/** Seconds per hour of the day (0-23), all weekdays folded together: the listening clock. */
export function byHour(hours: number[]): number[] {
	return Array.from({ length: 24 }, (_, h) =>
		Array.from({ length: 7 }, (_, d) => hours[d * 24 + h] ?? 0).reduce((a, b) => a + b, 0)
	);
}

export type ListenerType = 'loyalist' | 'replayer' | 'explorer' | 'curator';

/** Which kind of listener the year shows, from the shape of the numbers. First match wins: one
 *  artist with a quarter of the time, one song with a twentieth of the plays (or few songs played
 *  many times each), mostly different songs, else a bit of everything. */
export function listenerType(s: {
	secs: number;
	plays: number;
	songs: number;
	topArtistSecs: number;
	topSongPlays: number;
}): ListenerType {
	if (s.secs && s.topArtistSecs / s.secs >= 0.25) return 'loyalist';
	if (s.plays && (s.topSongPlays / s.plays >= 0.05 || s.plays / Math.max(s.songs, 1) >= 4))
		return 'replayer';
	if (s.plays && s.songs / s.plays >= 0.6) return 'explorer';
	return 'curator';
}

/** A song's length ("3:45", "1:02:10") in seconds; 0 when unknown. */
export function lengthOf(duration: string | null | undefined): number {
	const m = /^(?:(\d+):)?(\d+):(\d{2})$/.exec(duration?.trim() ?? '');
	return m ? (Number(m[1] ?? 0) * 60 + Number(m[2])) * 60 + Number(m[3]) : 0;
}

/** How many times a song `duration` long fits into `secs`; 0 when its length is unknown. */
export function backToBack(secs: number, duration: string | null | undefined): number {
	const len = lengthOf(duration);
	return len ? Math.floor(secs / len) : 0;
}

/** Where a slide's song starts: a third of the way in, where a chorus usually is, with at least
 *  45 s left to hear. From the top when the length is unknown. */
export function previewAt(duration: string | null | undefined): number {
	const len = lengthOf(duration);
	return Math.max(0, Math.min(Math.round(len / 3), len - 45));
}

/** A starburst as a CSS `clip-path`: `points` spikes, the inner corners at `inner` of the radius. */
export function burst(points = 14, inner = 0.8): string {
	const corners = Array.from({ length: points * 2 }, (_, i) => {
		const r = (i % 2 ? inner : 1) * 50;
		const a = (i / (points * 2)) * 2 * Math.PI - Math.PI / 2;
		return `${(50 + Math.cos(a) * r).toFixed(2)}% ${(50 + Math.sin(a) * r).toFixed(2)}%`;
	});
	return `polygon(${corners.join(',')})`;
}

/** The index of the largest value; the earliest on a tie, `null` when nothing is above 0. */
const peakOf = (xs: number[]): number | null => {
	let top = -1;
	xs.forEach((x, i) => {
		if (x > 0 && (top < 0 || x > xs[top])) top = i;
	});
	return top < 0 ? null : top;
};

/** Minutes per month (index 0-11) from `days` (`[2026-10-17, secs]`), and the busiest month. */
export function byMonth(days: [string, number][]): { minutes: number[]; busiest: number | null } {
	const secs = Array<number>(12).fill(0);
	for (const [key, s] of days) {
		const m = Number(key.slice(5, 7)) - 1;
		if (m >= 0 && m < 12 && s > 0) secs[m] += s;
	}
	return { minutes: secs.map((s) => Math.round(s / 60)), busiest: peakOf(secs) };
}

/** Seconds per weekday (0 = Sunday, as `hours`) and the busiest one. */
export function byWeekday(hours: number[]): { secs: number[]; busiest: number | null } {
	const secs = Array.from({ length: 7 }, (_, d) =>
		Array.from({ length: 24 }, (_, h) => hours[d * 24 + h] ?? 0).reduce((a, b) => a + b, 0)
	);
	return { secs, busiest: peakOf(secs) };
}

/** The hour of the day (0-23) with the most listening, `null` when nothing was heard. */
export const peakHour = (hours: number[]): number | null => peakOf(byHour(hours));

/** At least this many days between a year's first and last day with a play, or no comparison. */
export const YOY_MIN_DAYS = 28;

export interface Yoy {
	/** Minutes change against the earlier year, whole percent, never NaN or infinite. */
	percent: number;
	dir: 'up' | 'down' | 'same';
	/** This year's #1 artist and song, and how many places up they came from in the earlier
	 *  year's list (0 = was #1 too); `moved` is `null` when they weren't in it at all. */
	artist: { name: string; moved: number | null } | null;
	song: { id: string; moved: number | null } | null;
}

/** This year against `prev` (the year before, as its own `Stats`). `null` when there is nothing to
 *  compare honestly: either year empty, or less than `YOY_MIN_DAYS` of history in the earlier one. */
export function yoy(cur: ListeningStats, prev: ListeningStats): Yoy | null {
	if (!(prev.secs > 0) || !(cur.secs > 0)) return null;
	const keys = prev.days.filter(([, s]) => s > 0).map(([k]) => k).sort();
	if (keys.length < 2) return null;
	const span = (dateOf(keys[keys.length - 1]).getTime() - dateOf(keys[0]).getTime()) / 864e5;
	if (!(span >= YOY_MIN_DAYS)) return null;
	const percent = Math.round(((cur.secs - prev.secs) / prev.secs) * 100);
	const was = (i: number) => (i < 0 ? null : i);
	const a = cur.topArtists[0];
	const s = cur.topSongs[0];
	return {
		percent,
		dir: percent > 0 ? 'up' : percent < 0 ? 'down' : 'same',
		artist: a ? { name: a.name, moved: was(prev.topArtists.findIndex((x) => x.name === a.name)) } : null,
		song: s
			? { id: s.song.video_id, moved: was(prev.topSongs.findIndex((x) => x.song.video_id === s.song.video_id)) }
			: null
	};
}

/** The decade (1990, 2010...) most of the top songs' plays belong to, from their release `year`;
 *  `null` when no top song carries one (the year is only known for songs seen on an album page or
 *  a queue byline). `share` is of the plays of songs that have a year. */
export function decadeOf(songs: ListeningStats['topSongs']): { decade: number; share: number } | null {
	const by = new Map<number, number>();
	let total = 0;
	for (const { song, plays } of songs) {
		const y = /^\d{4}$/.test(song.year ?? '') ? Number(song.year) : 0;
		if (y < 1900 || !(plays > 0)) continue;
		const d = Math.floor(y / 10) * 10;
		by.set(d, (by.get(d) ?? 0) + plays);
		total += plays;
	}
	let best: [number, number] | null = null;
	for (const e of by) if (!best || e[1] > best[1] || (e[1] === best[1] && e[0] < best[0])) best = e;
	return best ? { decade: best[0], share: best[1] / total } : null;
}

/** The song played most times in a single day, from each candidate's `recapSongDays`
 *  (`[day, plays]`): the day and its plays, the earlier day on a tie. `null` with no plays. */
export function repeatsInDay(
	songs: { id: string; days: [string, number][] }[]
): { id: string; day: string; plays: number } | null {
	let top: { id: string; day: string; plays: number } | null = null;
	for (const { id, days } of songs)
		for (const [day, plays] of days)
			if (plays > 0 && (!top || plays > top.plays || (plays === top.plays && day < top.day)))
				top = { id, day, plays };
	return top;
}

/** The share card's chips in a row of `max` px with `gap` between: the left edge of each that
 *  fits, in order; the first that doesn't (and all after it) is dropped. */
export function flowChips(widths: number[], max: number, gap: number): number[] {
	const xs: number[] = [];
	let at = 0;
	for (const w of widths) {
		if (at + w > max) break;
		xs.push(at);
		at += w + gap;
	}
	return xs;
}
