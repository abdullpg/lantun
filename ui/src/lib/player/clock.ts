/** Seconds as "1:24", or "1:02:05" past an hour. */
export function fmtClock(secs: number): string {
	if (!Number.isFinite(secs) || secs <= 0) return '0:00';
	const t = Math.floor(secs);
	const h = Math.floor(t / 3600);
	const m = Math.floor((t % 3600) / 60);
	const mm = h ? String(m).padStart(2, '0') : String(m);
	return `${h ? `${h}:` : ''}${mm}:${String(t % 60).padStart(2, '0')}`;
}