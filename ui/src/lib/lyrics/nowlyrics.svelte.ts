import * as api from '../api';
import { annotate } from '../plugins/plugins.svelte';
import { currentLocale, pushLocaleToRust } from '../i18n.svelte';
import { playback, prefs } from '../player/player.svelte';

/** "3:21" / "1:02:03" → seconds. */
export function durationSecs(d?: string): number | undefined {
	if (!d) return undefined;
	const parts = d.split(':').map(Number);
	if (!parts.length || parts.some(Number.isNaN)) return undefined;
	return parts.reduce((a, b) => a * 60 + b, 0);
}

/** The playing song's lyrics in this window, by videoId: what the line under the now-playing cover
 *  draws. Every LyricsView writes what it fetched and what its source picker changed (another
 *  source, a timing nudge), so the line never disagrees with the lyrics tab beside it. */
export const nowLyrics = $state({ id: '', lyrics: null as api.Lyrics | null });
/** The enrichment in flight. Every mounted lyrics view reports the same song, and without this
 *  each one started its own round of translation requests. */
let running: api.Lyrics | null = null;
/** Bumped by every new round, so a slower earlier one can't write over it. */
let round = 0;

/** A late answer for a song that has since moved on is dropped. */
export function setNowLyrics(id: string, lyrics: api.Lyrics | null) {
	if (playback.now?.videoId !== id) return;
	nowLyrics.id = id;
	nowLyrics.lyrics = lyrics;
	if (lyrics && prefs.lyricsTranslate) enrich(id, lyrics);
}

/** For a setting that changed under the song on screen (translation on, provider, model). */
export function refreshNowLyricsTranslation() {
	running = null;
	if (nowLyrics.lyrics) setNowLyrics(nowLyrics.id, nowLyrics.lyrics);
}

/** Fire-and-forget. The backend answers at once when a song is already done for the current
 *  destination and engine, and redoes it when either changed. A failed call leaves the lyrics as
 *  they were. */
async function enrich(id: string, lyrics: api.Lyrics) {
	// By object: views share one fetched answer, while a source pick hands in a new one that has
	// to be translated again even if it looks the same.
	if (lyrics === running) return;
	running = lyrics;
	const mine = ++round;
	// What the song is, for Groq to read the lyric in context. Only when it is the one playing.
	const now = playback.now;
	const song =
		now?.videoId === id
			? { title: now.title, artists: now.artists, album: now.album, albumId: now.album_id }
			: undefined;
	try {
		const result = await api.translateLyrics(id, song);
		// The cache still held the previous source (a pick is shown before it is stored): an answer
		// for other lyrics must not take the picked ones off the screen.
		const same =
			result.provider === lyrics.provider &&
			result.lines.length === lyrics.lines.length &&
			result.lines.every((l, i) => l.text === lyrics.lines[i].text);
		if (same && mine === round && prefs.lyricsTranslate && nowLyrics.id === playback.now?.videoId)
			nowLyrics.lyrics = result;
	} catch {
		// the untranslated lyric stays up
	}
	if (mine === round) running = null;
}

let pending: { id: string; p: Promise<api.Lyrics | null> } | undefined;

/** The song's lyrics, one `get_lyrics` however many views ask at once: the backend shares no fetch
 *  in flight, so the line and the lyrics tab opening on a new song walked the provider list twice. */
export function lyricsFor(now: api.NowPlaying): Promise<api.Lyrics | null> {
	if (pending?.id === now.videoId) return pending.p;
	const p = ask(now);
	const done = () => {
		if (pending?.p === p) pending = undefined;
	};
	p.then(done, done);
	pending = { id: now.videoId, p };
	return p;
}

/** The player announces a song before its stream is resolved (`loading`). A row with no length of
 *  its own gets one from the resolve, so wait for it: matching without it picks the wrong cut. */
function resolved(id: string): Promise<api.NowPlaying | null> {
	return new Promise((done) => {
		const stop = $effect.root(() => {
			$effect(() => {
				const now = playback.now;
				if (now?.videoId === id && now.streamClient === 'loading') return;
				queueMicrotask(() => {
					stop();
					done(now?.videoId === id ? now : null);
				});
			});
		});
	});
}

async function ask(first: api.NowPlaying): Promise<api.Lyrics | null> {
	const now =
		first.duration || first.streamClient !== 'loading' ? first : await resolved(first.videoId);
	if (!now) return null;
	const lyrics = await api.getLyrics({
		videoId: now.videoId,
		title: now.title,
		artists: now.artists,
		// From now-playing, not the queue row: on a gapless advance the queue event lands after
		// this one, and the previous song's album makes LRCLIB miss.
		album: now.album ?? undefined,
		// The track's own length, NOT playback.duration, which still holds the previous track's
		// value for a moment after a track change.
		duration: durationSecs(now.duration)
	});
	return annotate(lyrics, now);
}

// Translation switched on (also by the settings arriving at startup) or the app's language changed:
// redo the song on screen. The locale is written to Rust first, since that is what it translates to.
$effect.root(() => {
	$effect(() => {
		const locale = currentLocale.id;
		if (prefs.lyricsTranslate) pushLocaleToRust(locale).finally(refreshNowLyricsTranslation);
	});
});
