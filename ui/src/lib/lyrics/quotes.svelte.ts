// Lyric lines the listener kept, with the day and where in the song they are, so one can be played
// from again. Kept in the webview's storage, newest first.
import type { SongItem } from '../api';
import { t } from '../i18n.svelte';
import { toast } from '../player/player.svelte';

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
	save();
	return !had;
}

const save = () => localStorage.setItem(KEY, JSON.stringify(quotes.all));

/** Takes a kept line out, and offers to put it back where it was. */
export function dropQuote(q: Quote): void {
	const at = quotes.all.findIndex((x) => x.song.video_id === q.song.video_id && x.secs === q.secs);
	if (at < 0) return;
	const kept = $state.snapshot(quotes.all[at]) as Quote;
	quotes.all = quotes.all.filter((_, i) => i !== at);
	save();
	toast.info(t('quotes.dropped'), {
		label: t('quotes.undo'),
		run: () => {
			if (quotes.all.some((x) => x.song.video_id === kept.song.video_id && x.secs === kept.secs)) return;
			quotes.all = [...quotes.all.slice(0, at), kept, ...quotes.all.slice(at)];
			save();
		}
	});
}
