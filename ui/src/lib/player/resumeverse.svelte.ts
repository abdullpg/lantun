// A song the app was closed on comes back paused, mid-line. Once per launch, offer to pick it up
// from the start of that line instead.
import * as api from '../api';
import { t } from '../i18n.svelte';
import { isGap } from '../lyrics/lyricgap';
import { lyricsFor, setNowLyrics } from '../lyrics/nowlyrics.svelte';
import { playback, toast } from './player.svelte';
import { verseStart } from '../lyrics/verse';

/** Only the queue restored at launch comes up this soon, paused and already well into a song. */
const LAUNCH_MS = 20_000;
/** Earlier than this there is nothing to lose by starting where it stopped. */
const MIN_SECS = 15;

export function offerVerse(): () => void {
	const since = performance.now();
	let done = false;
	return $effect.root(() => {
		$effect(() => {
			const now = playback.now;
			if (done || !now || !playback.paused || playback.position < MIN_SECS) return;
			done = true;
			if (performance.now() - since > LAUNCH_MS) return;
			const left = playback.position;
			lyricsFor(now)
				.then((lyrics) => {
					setNowLyrics(now.videoId, lyrics);
					if (!lyrics?.synced) return;
					const secs = verseStart(lyrics.lines, left, lyrics.offset_ms ?? 0, isGap);
					if (secs === null || left - secs < 1) return;
					// Still the same song, still untouched.
					if (playback.now?.videoId !== now.videoId || !playback.paused) return;
					toast.info(t('quotes.resume_offer'), {
						label: t('quotes.resume'),
						run: () =>
							void api
								.playIndex(playback.queue.currentIndex, secs)
								.catch((e) => toast.error(String(e)))
					});
				})
				.catch(() => {});
		});
	});
}
