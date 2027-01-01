// Lyrics: fetching, translating, facts and the editor.

import { invoke } from '@tauri-apps/api/core';

// --- lyrics ---------------------------------------------------------------------------------
/** YouTube's "most replayed" slices of a song, `[start_ms, length_ms, 0..1]`. */
export const mostReplayed = (videoId: string) =>
	invoke<[number, number, number][]>('most_replayed', { videoId });

export interface LyricWord {
	text: string;
	start_ms: number;
	end_ms: number;
	/** Background vocals, with timings of their own; drawn smaller, under the lead (`lyricvoices.ts`). */
	bg?: boolean;
}
export interface LyricLine {
	/** Start cue in milliseconds; present ⇔ the line is synced. */
	time_ms?: number;
	end_time_ms?: number;
	text: string;
	words?: LyricWord[];
	translation?: string;
	/** Latin-script reading of `text` (#202). Word-timed only when Apple Music wrote it. */
	romanized?: string;
	romanized_words?: LyricWord[];
	/** Which singer: `v1`, `v2`, ... and `v1000` for everyone together. A second singer's lines
	 *  sit on the opposite side (`lyricvoices.ts`), named by `Lyrics.singers`. */
	agent?: string;
}
/** Singers' names by the `agent` their lines carry (`{ v1: 'Lady Gaga' }`). A singer with no name
 *  has no entry. */
export type Singers = Record<string, string>;
export interface Lyrics {
	/** Attribution for the panel footer ("LRCLIB", "Source: Musixmatch", …). */
	source: string;
	/** Id of the provider that answered (`LyricsProvider.id`). */
	provider: string;
	synced: boolean;
	instrumental: boolean;
	lines: LyricLine[];
	/** The source was picked by hand for this song (or its timing nudged). */
	pinned: boolean;
	/** Timed to another cut (a longer version, or the song under a music video): plain until nudged. */
	unaligned?: boolean;
	/** Timing nudge in ms, positive = lyrics later. */
	offset_ms: number;
	/** Limusic's revision of the lyric. Absent from every other source. */
	revision?: number;
	/** Who synced a community lyric on Limusic, oldest first. Absent everywhere else. */
	authors?: string[];
	/** The provider Limusic mirrored the lyric from ("Boidu"). Absent everywhere else. */
	via?: string;
	/** Limusic's names for the singers (#768): one goes above the first line of each turn.
	 *  Absent when it names nobody, and from every other source. */
	singers?: Singers;
	/** "lang|provider" when the translations are ours; absent on ones the lyrics came with. */
	translated_to?: string;
}
// A type, not an interface: `invoke` takes a record, and only a type alias is assignable to one.
export type LyricsTrack = {
	videoId: string;
	title: string;
	artists: string;
	album?: string;
	duration?: number;
	/** Title and artist typed in the source picker, not the song's own. */
	searched?: boolean;
};
/** Cached on the Rust side, down the user's provider order. `null` = none found. `source` asks that
 *  one provider alone and caches nothing (the source picker's preview); it rejects when the
 *  provider couldn't be reached, which is not the same as it having no lyrics. */
export const getLyrics = (args: LyricsTrack & { source?: string }) =>
	invoke<Lyrics | null>('get_lyrics', args);
/** Translate whatever lines don't already have one, to the user's locale (Settings ▸ Lyrics).
 *  A no-op, returning the lyrics unchanged, once every line already has a translation. */
export const translateLyrics = (
	videoId: string,
	song?: { title: string; artists: string; album?: string | null; albumId?: string | null }
) => invoke<Lyrics>('translate_lyrics', { videoId, song });
/** Current text-capable models available to the user's Groq key. The key stays in Rust. */
export const groqModels = () => invoke<string[]>('groq_models');
/** Keep `source`'s lyrics for this song, or (`null`) hand it back to the provider order. */
export const chooseLyricsSource = (args: LyricsTrack & { source: string | null }) =>
	invoke<Lyrics | null>('choose_lyrics_source', args);
export const setLyricsOffset = (videoId: string, offsetMs: number) =>
	invoke<void>('set_lyrics_offset', { videoId, offsetMs });
/** Where the lyric editor starts: the song's lyrics as their provider sent them (no romanization
 *  this app worked out), or `null` when nothing has any. */
export interface LyricsEditorStart {
	lyrics: Lyrics | null;
	/** The revision the service has live for the song: what a submission is based on. */
	base_revision: number | null;
}
export const lyricsEditorStart = (t: LyricsTrack) =>
	invoke<LyricsEditorStart>('lyrics_editor_start', {
		videoId: t.videoId,
		title: t.title,
		artists: t.artists,
		album: t.album,
		duration: t.duration
	});
/** One provider's lyrics for the editor to start from, as it sent them. `null`: it has none (an
 *  instrumental counts as none); rejects when it couldn't be reached. */
export const lyricsEditorSource = (t: LyricsTrack, source: string) =>
	invoke<Lyrics | null>('lyrics_editor_source', {
		videoId: t.videoId,
		title: t.title,
		artists: t.artists,
		album: t.album,
		duration: t.duration,
		source
	});
/** Each word's romanization, per line as the editor split it, `null` where a word needs none: the
 *  editor's hint under each word (#676), never submitted. */
export const lyricsWordReadings = (lines: string[][]) =>
	invoke<(string | null)[][]>('lyrics_word_readings', { lines });
/** `lyrics` with the romanization the player would add, timed by the words where it can be: the
 *  lyric editor's preview. */
export const lyricsRomanize = (lyrics: Lyrics) => invoke<Lyrics>('lyrics_romanize', { lyrics });
/** A pasted or picked lyric file (TTML, eLRC, LRC) as lines, by the parsers the providers use.
 *  Empty for plain text. Rejects with `too_large` over 1 MB. */
export const lyricsParse = (text: string) => invoke<LyricLine[]>('lyrics_parse', { text });
/** Word-synced lines as an Enhanced LRC file, through a save dialog that offers
 *  "Artist - Title.lrc". `false` when the dialog was cancelled and nothing was written. */
export const saveSyncedLyrics = (title: string, artists: string, lines: LyricLine[]) =>
	invoke<boolean>('save_synced_lyrics', { title, artists, lines });
/** A position read from the player this instant and the wall-clock time (Unix ms) of the read:
 *  what the lyric editor places a tap with (`stampTap`). `null` with nothing loaded. */
export interface PlaybackClock {
	position: number;
	atMs: number;
	speed: number;
	paused: boolean;
}
export const playbackClock = () => invoke<PlaybackClock | null>('playback_clock');
export interface LyricsProvider {
	id: string;
	name: string;
	on: boolean;
}
/** Every provider in the user's order (setting `lyrics_providers`: ids, `-id` switched off). */
export const lyricsProviders = () => invoke<LyricsProvider[]>('lyrics_providers');
/** What can be measured about the lyrics a song shows, against the other sources saved for it. */
export type LyricsFacts = {
	agreed: number;
	compared: number;
	lines: number;
	mostLines: number;
	evenWords: boolean;
};
export const lyricsFacts = (videoId: string) => invoke<LyricsFacts | null>('lyrics_facts', { videoId });