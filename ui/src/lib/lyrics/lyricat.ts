import type { LyricLine, LyricWord } from '../api/lyrics';
import { chorusOf } from './kinetic/core.ts';

/** What is being sung at `ms` in synced lines: the line, its words when they are timed, and how far
 *  into the line that moment is (0 to 1). An empty `text` is a stretch with nobody singing. */
export function lyricAt(
	lines: LyricLine[],
	ms: number,
	romanized = false
): { text: string; words?: LyricWord[]; done: number } | null {
	let i = -1;
	for (let n = 0; n < lines.length; n++) {
		const t = lines[n].time_ms;
		if (t !== undefined && t <= ms) i = n;
	}
	if (i < 0) return lines.length ? { text: '', done: 0 } : null;
	const line = lines[i];
	const from = line.time_ms!;
	const to = line.end_time_ms ?? lines[i + 1]?.time_ms ?? from + 4000;
	// A line stays up a moment after its last word, then the gap is a gap.
	if (line.end_time_ms !== undefined && ms > to + 1500) return { text: '', done: 0 };
	const latin = romanized && line.romanized?.trim();
	const words = latin ? line.romanized_words : line.words;
	return {
		text: (latin ? line.romanized! : line.text).trim(),
		words: words?.length ? words : undefined,
		done: Math.min(1, Math.max(0, (ms - from) / Math.max(1, to - from)))
	};
}

/** The stretches YouTube's listeners replay most, as [from, to] in ms, from its
 *  `[start, length, 0..1]` slices. The opening is left out: every replay starts there. */
export function hotSpans(slices: [number, number, number][]): [number, number][] {
	const last = slices[slices.length - 1];
	const total = last ? last[0] + last[1] : 0;
	const mid = slices.filter(([from, long]) => from >= total * 0.08 && from + long <= total * 0.97);
	if (!mid.length) return [];
	const max = Math.max(...mid.map((s) => s[2]));
	const mean = mid.reduce((sum, s) => sum + s[2], 0) / mid.length;
	// A flat graph has no favourite part.
	if (max - mean < 0.08) return [];
	const out: [number, number][] = [];
	for (const [from, long, score] of mid) {
		if (score < mean + (max - mean) / 2) continue;
		const prev = out[out.length - 1];
		if (prev && from - prev[1] < 3000) prev[1] = from + long;
		else out.push([from, from + long]);
	}
	return out.filter(([from, to]) => to - from >= 4000);
}

/** Where the chorus is sung, as [from, to] in ms: the same reading of it the kinetic lyrics use
 *  (lines that come back as a block). */
export function chorusSpans(lines: LyricLine[]): [number, number][] {
	const sung = lines.filter((l) => l.time_ms !== undefined && l.text.trim());
	const chorus = chorusOf(sung.map((l) => l.text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')));
	const out: [number, number][] = [];
	sung.forEach((l, i) => {
		if (!chorus.has(i)) return;
		const to = l.end_time_ms ?? sung[i + 1]?.time_ms ?? l.time_ms! + 4000;
		// Neighbouring lines make one stretch, across the breath between them.
		if (chorus.has(i - 1) && l.time_ms! - out[out.length - 1][1] < 3000) out[out.length - 1][1] = to;
		else out.push([l.time_ms!, to]);
	});
	return out;
}
