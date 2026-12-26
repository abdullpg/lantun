// Preferences, the video surface and the signed-in account.

import * as api from '../../api';
import type { Account, SongItem } from '../../api';
import { link } from '../../integrations/link.svelte';
import { appearance } from '../../theme/theme.svelte';
import { np, playback } from './now.svelte';
import { toast } from './toasts.svelte';

/**
 * Backend settings the app has to know outside the settings modal (which holds the rest in its own
 * local state). Hydrated once in `initApp`; the modal writes here too, so a toggle takes effect
 * without a reload.
 */
export const prefs = $state({
	musicVideos: false,
	/** `discord_rpc`. Two places toggle it (the titlebar button and the Discord settings tab) and
	 *  each drew its own indicator, so turning it off in one left the other stale. One owner. */
	discordRpc: false,
	/** Linux: mpv draws the music video under the page (nativevideo.rs) instead of a `<video>`
	 *  element. Cleared if it turns out there is no GL surface, which hands the picture back. */
	nativeVideo: false,
	/** `ambient_light`: the player view glows with the music video's colours (Ambient.svelte). */
	ambient: false,
	/** `autoplay`: the queue keeps going with similar songs. Switched from the queue panel as well
	 *  as Settings, so both read it here. */
	autoplay: true,
	/** The Scrobbling tab's on switch (`lastfm_config.enabled`). The track menu offers "Edit
	 *  scrobble" only while it is on, so a user who paused scrobbling isn't shown it. */
	scrobbling: true,
	/** `lyrics_translate`: off by default (sends each untranslated line to Google Translate —
	 *  see the setting's own hint). `nowlyrics.svelte.ts` reads this once a song's lyrics load. */
	lyricsTranslate: false,
	/** `offline_mode`: only downloaded and local tracks play (`AppState::resolve`). Mirrored here,
	 *  not just read inside the Settings dialog, so the player bar can show a persistent reminder
	 *  that it's on — otherwise a track that refuses to start looks broken instead of expected. */
	offlineMode: false
});

/** Rust drops the upcoming autoplay tracks when this goes off, and tops a short queue up when it
 *  comes on, so the queue shows what will actually play. */
export function setAutoplay(on: boolean): void {
	// While the bar controls a linked phone, Rust sends this to the phone; ours stays as it is.
	if (!link.remote) prefs.autoplay = on;
	playback.queue.autoplay = on;
	api.setSetting('autoplay', on ? 'true' : 'false').catch((e) => toast.error(String(e)));
}

/** Linux: the tracks mpv has the music video for (`video-ready`), so the view knows a picture is
 *  coming rather than showing a black box for a track with none.
 *  ponytail: grows by one short key per music video played, for the session. */
export const videoReady: Record<string, true> = $state({});

/** videoId → the in-flight or settled loopback URL for its music video (null when it has none).
 *
 *  It lives here, not in `NowPlaying`, because the layout unmounts that component whenever the
 *  player view is closed. Without this, reopening the view re-runs `video_stream`, which is up to
 *  two `/player` round trips to YouTube that the user sits through every single time. Storing the
 *  promise rather than the value also means the prefetch below and the view's own request are the
 *  same request when they overlap.
 *
 *  ponytail: bounded by insertion order, not use. The Rust side keeps eight too, so anything
 *  evicted here is still a cheap answer there. */
const videoUrls = new Map<string, Promise<string | null>>();

/** The picture ladder YouTube publishes, snapped up so the box is never upscaled, capped at 720
 *  because that is already more than the player view's box gets on a 1080p screen. `368` is what
 *  the window keeps from the box's height at the default root font size: the capsule and the dock,
 *  the view's padding, and the title block under the picture (`VIDEO_SIDE` in NowPlaying.svelte).
 *  If any of those changes height, this does. */
export function wantedVideoHeight() {
	const px = window.innerHeight - 368;
	return [360, 480, 720].find((h) => h >= px) ?? 720;
}

/** The loopback URL for a track's music video, resolving it at most once. */
export function videoUrlFor(videoId: string): Promise<string | null> {
	let p = videoUrls.get(videoId);
	if (!p) {
		// Silent on failure: a null answer is the ordinary case (the track has no video stream),
		// and the artwork staying put is already the right thing to show.
		p = api.videoStream(videoId, wantedVideoHeight()).catch(() => null);
		if (videoUrls.size >= 8) videoUrls.delete(videoUrls.keys().next().value!);
		videoUrls.set(videoId, p);
	}
	return p;
}

/** Forget a URL the element could not load, here and in Rust, so the next open resolves a fresh
 *  one instead of failing the same way. */
export function forgetVideoUrl(videoId: string) {
	videoUrls.delete(videoId);
	api.forgetVideoStream(videoId).catch(() => {});
}

/** No-op when the user has turned the auto-open off (#64): playback starts, the view stays put. */
export const openPlayer = () => {
	if (appearance.openPlayerOnPlay) np.open = true;
};

/** Play one track (a search row, a song card, a shelf), and show it. `start` is in seconds. */
export function playSong(song: SongItem, start?: number) {
	openPlayer();
	return api.play(song, start);
}

export const auth = $state({
	account: null as Account | null,
	// Bumped on every sign-in/out. The root layout keys the page on it, so the current route
	// remounts and refetches — home/browse data is per-account and otherwise stays stale until
	// the user navigates away and back.
	epoch: 0
});
