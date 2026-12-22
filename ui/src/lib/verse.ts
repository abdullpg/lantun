// Where the line being sung at `posSecs` begins, in seconds, so a song can be picked up from the
// start of its verse rather than from the middle of a word. `null` before the first sung line.
type Line = { time_ms?: number | null; text: string };

export function verseStart(
	lines: Line[],
	posSecs: number,
	offsetMs: number,
	gap: (text: string) => boolean
): number | null {
	const ms = posSecs * 1000 - offsetMs;
	let start: number | null = null;
	for (const l of lines) {
		if (l.time_ms == null) continue;
		if (l.time_ms > ms) break;
		// A break has nothing to sing: stay on the line before it.
		if (!gap(l.text)) start = l.time_ms;
	}
	return start === null ? null : Math.max(0, (start + offsetMs) / 1000);
}
