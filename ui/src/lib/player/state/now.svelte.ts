// What is playing now, and what this machine can do with it.

import * as api from '../../api';
import { browser } from '$app/env';
import type { NowPlaying, QueueState, Rating } from '../../api';
import { t } from '../../i18n.svelte';
import { setWebPref } from '../../system/webprefs';

function readStorage(key: string): string | null {
	if (!browser) return null;
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

export const playback = $state({
	now: null as NowPlaying | null,
	queue: { items: [], currentIndex: 0 } as QueueState,
	paused: false,
	position: 0,
	/** `performance.now()` when `position` last arrived. Ticks land at ~4 Hz, so `position` on its
	 *  own is a sample up to 250 ms old; anything that has to line up with the audio *right now*
	 *  (the player view's music video) extrapolates from this instead of trusting it directly. */
	positionAt: 0,
	duration: 0,
	volume: 100,
	// Session effects, seeded from the backend and mirrored between windows. Never persisted.
	speed: 1,
	semitones: 0,
	// Session-only: mpv starts without it every launch.
	karaoke: false,
	reverb: { ...api.DEFAULT_REVERB },
	// Rating of the current track — seeded from its real `likeStatus` on each change, then
	// optimistic on toggle. Owned here rather than in `ratings` below because the mini player is a
	// separate webview with its own module instance: the backend reseed is what keeps them agreeing.
	rating: 'indifferent' as Rating
});

/**
 * The full-window now-playing view (NowPlaying.svelte): big artwork, plus the Queue/Lyrics/Comments tabs.
 * It lives here rather than in the layout because starting something playing opens it, and every
 * "play this" path already goes through this module. The open has to happen at the click: a
 * gapless advance looks exactly like a user play from the `now-playing` event alone.
 */
export const np = $state({
	open: false,
	tab: 'queue' as 'queue' | 'lyrics' | 'comments',
	/** The player view's right column, folded away to a thin rail. Remembered. */
	sideHidden: readStorage('np_side_hidden') === '1'
});
export function hideNpSide(hidden: boolean): void {
	np.sideHidden = hidden;
	setWebPref('np_side_hidden', hidden ? '1' : '0');
}

/**
 * A row's own click-to-play (`TrackRow.svelte`) has no promise to await — `onplay()` fires a
 * backend request and returns immediately, so without this the row sits inert until the
 * `now-playing` event lands. Set right at the click, cleared by that event (or a timeout, for the
 * rare path that errors out somewhere this module never hears about) so the row can show a
 * spinner in between instead of looking like the click did nothing.
 */
export const pendingPlay = $state({ videoId: null as string | null });
let pendingPlayTimer: ReturnType<typeof setTimeout> | undefined;
/** Nothing to hear yet: a play request is in flight, or the track's stream is still resolving. */
export const trackLoading = () => !!pendingPlay.videoId || playback.now?.streamClient === 'loading';

export function beginPlayFeedback(videoId: string) {
	pendingPlay.videoId = videoId;
	clearTimeout(pendingPlayTimer);
	pendingPlayTimer = setTimeout(() => clearPendingPlay(), 10_000);
}

export function clearPendingPlay() {
	clearTimeout(pendingPlayTimer);
	pendingPlay.videoId = null;
}

/** Which views are fully over the routed page: set once a view's fly or fade in is done, cleared
 *  when its way out starts. While either holds, the layout takes the page out of rendering. */
export const pageCover = $state({ player: false, theater: false, recap: false });

/** Whether a view is in the DOM: from the moment it opens until its way out has finished, which
 *  is later than the flag that asked for it (`np.open`, `ui.theaterOpen`). Set by the view. */
export const viewUp = $state({ player: false, theater: false });

/** The webview's own connectivity signal — not `reconnect.ts`'s real probe (that one asks whether
 *  YouTube Music itself answers), just whether the OS reports a network at all. Good enough to grey
 *  out "Download": starting a fetch with no adapter up fails straight away anyway, and the probe's
 *  three-trigger ladder is overkill for a button's disabled state. */
export const net = $state({ online: typeof navigator === 'undefined' || navigator.onLine });
api.setOfflineReason(() => (net.online ? null : t('errors.offline_write')));

/** Every videoId with a finished download, kept in sync with the `downloads` table instead of
 *  asking `api.isDownloaded` per row — a list of hundreds of tracks would otherwise fire hundreds
 *  of IPC calls just to paint a small thumbnail badge (`TrackRow.svelte`). */
export const downloadedIds = $state({ ids: new Set<string>(), cached: new Set<string>() });

let downloadedSeq = 0;

export async function refreshDownloadedIds() {
	const seq = ++downloadedSeq;
	try {
		const [rows, cached] = await Promise.all([api.listDownloads(), api.cachedIds()]);
		if (seq !== downloadedSeq) return;
		downloadedIds.ids = new Set(rows.filter((r) => r.state === 'done').map((r) => r.videoId));
		downloadedIds.cached = new Set(cached);
	} catch {
		// Left as it was: a stale badge is harmless, unlike clearing it out from under a real download.
	}
}