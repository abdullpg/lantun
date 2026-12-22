// Lyric lines the listener kept, with the day and where in the song they are, so one can be played
// from again. Kept in the webview's storage, newest first.
import type { SongItem } from './api';

export type Quote = { song: SongItem; secs: number; text: string; at: number };

const KEY = 'lantun:quotes';
const MAX = 200;

function load(): Quote[] {
	try {
		const all = JSON.parse(localStorage.getItem(KEY) ?? '[]');
		return Array.isArray(all) ? all.filter((q) => q?.song?.video_id && q.text) : [];
	} catch {
		return [];
	}
}

export const quotes = $state({ all: typeof localStorage === 'undefined' ? [] : load() });

export const isQuoted = (videoId: string | undefined, secs: number) =>
	quotes.all.some((q) => q.song.video_id === videoId && q.secs === secs);

/** Keeps the line, or drops it if it was already kept. True when it is now kept. */
export function toggleQuote(song: SongItem, secs: number, text: string): boolean {
	const had = isQuoted(song.video_id, secs);
	quotes.all = had
		? quotes.all.filter((q) => !(q.song.video_id === song.video_id && q.secs === secs))
		: [{ song: $state.snapshot(song) as SongItem, secs, text, at: Date.now() }, ...quotes.all].slice(0, MAX);
	localStorage.setItem(KEY, JSON.stringify(quotes.all));
	return !had;
}
