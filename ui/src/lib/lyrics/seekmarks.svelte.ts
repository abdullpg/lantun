// What the seek bars know about the playing song: its timed lyrics, the chorus read from them, and
// where YouTube says it is replayed most. Asked once per song, however many bars are up.
import * as api from '../api';
import { playback } from '../player/player.svelte';
import { lyricsFor, nowLyrics } from './nowlyrics.svelte';
import { chorusSpans, hotSpans } from './lyricat';

let own = $state.raw<{ id: string; lyrics: api.Lyrics | null }>();
let replay = $state.raw<{ id: string; spans: [number, number][] }>();
let asked = '';

$effect.root(() => {
	$effect(() => {
		const now = playback.now;
		if (!now || now.live) return;
		const id = now.videoId;
		// Not through `setNowLyrics`: that also translates, which nobody asked for by having a
		// progress bar on screen.
		if (nowLyrics.id !== id && own?.id !== id)
			lyricsFor(now).then(
				(lyrics) => (own = { id, lyrics }),
				() => {}
			);
		if (asked === id) return;
		asked = id;
		api.mostReplayed(id).then(
			(slices) => asked === id && (replay = { id, spans: hotSpans(slices) }),
			() => {}
		);
	});
});

/** Spans are [from, to] in the track's own ms. */
export function seekMarks() {
	const now = playback.now;
	const id = now?.videoId;
	const found = nowLyrics.id === id ? nowLyrics.lyrics : own?.id === id ? own?.lyrics : null;
	const lyrics = found?.synced && !now?.live ? found : null;
	const late = lyrics?.offset_ms ?? 0;
	const chorus = lyrics
		? chorusSpans(lyrics.lines).map(([from, to]): [number, number] => [from + late, to + late])
		: [];
	const hot = replay && replay.id === id ? replay.spans : [];
	// The line takes the chorus; where the words give none, the most replayed part.
	return { lyrics, chorus, hot, paint: chorus.length ? chorus : hot };
}
