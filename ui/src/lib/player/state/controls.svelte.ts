// Volume, seeking, tempo and repeat.

import * as api from '../../api';
import { fadeSkip } from '../fadeskip';
import { playback } from './now.svelte';
import { startRadio } from './starting.svelte';
import { toast } from './toasts.svelte';

// --- Volume ------------------------------------------------------------------------------------
// Shared by the player bar and the mini player, which means there is one behaviour to get right
// instead of two to keep in step.

// Live while dragging (the user hears it), coalesced to one update per frame so a drag doesn't
// flood IPC. One *frame*, not a 100ms throttle, because mpv has no volume ramp: `ao_apply_gain`
// (audio/out/ao.c) multiplies the next output buffer by the new gain and that's it, so every
// update is a step discontinuity in the waveform and the bigger the step the louder the click.
// At 100ms a drag landed as a handful of ~12dB jumps, which popped audibly; a frame keeps each
// step small enough to be masked by the music.
// ponytail: smaller steps, not a real ramp. If a fast drag still pops, slew toward the target in
// Rust (~30ms of small steps, cancelled by the next set_volume) rather than shrinking this again.
export let volFrame: number | null = null;

export function dragVolume(v: number) {
	fading?.stop(false);
	playback.volume = v;
	if (volFrame !== null) return;
	volFrame = requestAnimationFrame(() => {
		volFrame = null;
		api.setVolume(playback.volume);
	});
}

/** Pointer released: always send the final value, pending frame or not. */
export function commitVolume(v: number) {
	fading?.stop(false);
	clearTimeout(volSettle);
	volSettle = undefined;
	if (volFrame !== null) {
		cancelAnimationFrame(volFrame);
		volFrame = null;
	}
	playback.volume = v;
	api.setVolume(v);
	// Persisted here rather than in Rust's `set_volume`: a drag calls that once per frame and every
	// settings write is an fsync. A commit is one per gesture, and it's the level to reopen at.
	api.setSetting('volume', String(v)).catch(() => {});
}

/**
 * One keyboard step of volume (Ctrl+> / Ctrl+<). Live like a drag, so a held key gets one IPC per
 * frame instead of one per repeat, and persisted only once the presses stop: a settings write is an
 * fsync, and a run of taps is one gesture the same way a drag is.
 */
let volSettle: ReturnType<typeof setTimeout> | undefined;

export function nudgeVolume(delta: number) {
	dragVolume(Math.min(100, Math.max(0, playback.volume + delta)));
	clearTimeout(volSettle);
	volSettle = setTimeout(() => commitVolume(playback.volume), 400);
}

/**
 * Mouse wheel over the volume slider. Same gesture as a run of key presses, so it reuses the nudge
 * path (live per frame, persisted once the scrolling stops). preventDefault keeps the page from
 * scrolling underneath: Svelte only forces passive listeners on touch events, not wheel.
 */
export function wheelVolume(e: WheelEvent) {
	e.preventDefault();
	nudgeVolume(e.deltaY < 0 ? 5 : -5);
}

/**
 * Hold the Next button to fade out before it skips, instead of cutting the track dead — the same
 * linear-ramp shape the sleep timer's fade uses (sleepTimer.svelte.ts), just a couple of seconds
 * instead of ten. See fadeskip.ts for when the volume comes back.
 */
export const fadingOutToSkip = $state({ active: false });
let fading: ReturnType<typeof fadeSkip> | undefined;

export function fadeOutAndSkip() {
	if (fading) return; // already fading from a previous hold
	// A pending nudge would fire mid-fade and cancel it: save the level now.
	if (volSettle !== undefined) commitVolume(playback.volume);
	const next = () => api.nextTrack().catch((e) => toast.error(String(e)));
	if (playback.volume === 0) {
		next();
		return;
	}
	fadingOutToSkip.active = true;
	fading = fadeSkip({
		volume: () => playback.volume,
		setVolume: (v) => {
			playback.volume = v;
			api.setVolume(v);
		},
		track: () => playback.now,
		next,
		done: () => {
			fading = undefined;
			fadingOutToSkip.active = false;
		}
	});
}

/**
 * Session effects (the "Advanced" dialog). Show confirmed values while Rust applies an atomic
 * update; a missing pitch/reverb filter leaves the previous settings intact.
 */
export function setTempoPitch(speed: number, semitones: number, reverb = playback.reverb) {
	return api.setPlaybackParams(speed, semitones, reverb).catch((e) => {
		toast.error(String(e));
		playback.reverb = { ...playback.reverb }; // Discard a slider draft if Rust refused it.
	});
}
// playback-effects-check:end

/** The podcast skip (#500), in the episode's own seconds whatever the tempo. Past the end is the
 *  end, which advances the queue the way finishing the episode would. */
export const SKIP_SECS = 15;
export function skipBy(secs: number) {
	seekTo(playback.position + secs);
}

/** Seek the playing track to `secs`, clamped to its length. The bar moves at once instead of
 *  waiting for the next position tick. */
export function seekTo(secs: number) {
	const to = Math.max(0, Math.min(secs, playback.duration || Infinity));
	playback.position = to;
	playback.positionAt = performance.now();
	api.seek(to);
}

export function isUnavailableReason(k: string): k is api.KaraokeUnavailableReason {
	return ['not_installed', 'corrupt', 'vc_runtime', 'load_failed', 'proxy', 'stopped'].includes(k);
}

/**
 * Play `videoId` from `secs`: a timecode in a comment. The playing track just seeks; one that is
 * in the queue is jumped to; anything else (comments held on a track that has left the queue)
 * starts as a song radio. The last two hand the offset to the backend rather than seeking
 * afterwards, because a seek sent while the new track is still loading hits the old one or fails.
 */
export function playAt(videoId: string, secs: number, title?: string) {
	if (playback.now?.videoId === videoId) return seekTo(secs);
	const i = playback.queue.items.findIndex((s) => s.video_id === videoId);
	if (i >= 0) {
		api.playIndex(i, secs).catch((e) => toast.error(String(e)));
		return;
	}
	startRadio('song', videoId, title, secs);
}

// Mute *is* volume 0 — no separate flag, so dragging the slider off zero un-mutes for free and the
// icon can't disagree with what you hear. Remembers the level to come back to; falls back to 100
// when the user dragged to zero themselves (nothing was remembered).
let preMute = 100;

/** A mute that came from outside (media keys, the tray) is undone to the volume it replaced. */
export function noteOutsideMute() {
	preMute = playback.volume;
}

export function toggleMute() {
	fading?.stop(true); // mute the level they had, not one halfway down a fade
	const muted = playback.volume === 0;
	if (!muted) preMute = playback.volume;
	commitVolume(muted ? preMute || 100 : 0);
}

/** Hand over to the floating widget (Rust `mini.rs`); the app hides to the tray behind it. */
export function openMiniPlayer() {
	api.openMini().catch((e) => toast.error(String(e)));
}

/** Advance the repeat mode: off → all → one → off. */
export function cycleRepeat(): Promise<void> {
	const r = playback.queue.repeat ?? 'off';
	return api.setRepeat(r === 'off' ? 'all' : r === 'all' ? 'one' : 'off');
}
