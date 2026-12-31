// Sleep timer: pause playback once the chosen time is up, after a short fade instead of a hard
// cut. Lives entirely here, client-side — it only watches the clock (or, for "end of track", the
// current track's own remaining time) and calls the same `togglePause`/`setVolume` commands the
// player bar does; nothing is persisted, so it resets on reload like the other session effects
// (`playback.speed`, `karaoke` in player.svelte.ts).
import * as api from '../api';
import { playback } from './player.svelte';

export type SleepOption = 15 | 30 | 45 | 60 | 90 | 'end_of_track';

export const SLEEP_OPTIONS: SleepOption[] = [15, 30, 45, 60, 90, 'end_of_track'];

/** How long the fade to silence takes, run backwards from `endsAt`. */
const FADE_MS = 10_000;
const TICK_MS = 250;

export const sleepTimer = $state({
	/** `null` when off. When playback pauses, fade included — not when the menu was opened. */
	endsAt: null as number | null,
	/** What was picked, kept only so the menu can tick it; irrelevant once `endsAt` is `null`. */
	option: null as SleepOption | null
});

let tick: ReturnType<typeof setInterval> | undefined;
let restoreTimer: ReturnType<typeof setTimeout> | undefined;
let fading = false;
/** The volume to put back once the fade either finishes (paused) or is cancelled. */
let preFadeVolume = 100;

function sendVolume(level: number) {
	playback.volume = level;
	api.setVolume(level).catch(() => {});
}

function flushPendingRestore() {
	if (restoreTimer === undefined) return;
	clearTimeout(restoreTimer);
	restoreTimer = undefined;
	restoreVolume();
}

export function startSleepTimer(option: SleepOption) {
	if (
		option === 'end_of_track' &&
		(!playback.now || playback.now.live || !Number.isFinite(playback.duration) || playback.duration <= 0)
	) {
		return;
	}
	flushPendingRestore();
	const speed = Number.isFinite(playback.speed) && playback.speed > 0 ? playback.speed : 1;
	const ms =
		option === 'end_of_track'
			? Math.max(0, ((playback.duration - playback.position) / speed) * 1000)
			: option * 60_000;
	if (fading) restoreVolume(); // picking a new option mid-fade is not a cancel, just a reset
	fading = false;
	sleepTimer.option = option;
	sleepTimer.endsAt = Date.now() + ms;
	clearInterval(tick);
	tick = setInterval(check, TICK_MS);
	check();
}

export function cancelSleepTimer() {
	clearInterval(tick);
	tick = undefined;
	flushPendingRestore();
	if (fading) restoreVolume();
	fading = false;
	sleepTimer.endsAt = null;
	sleepTimer.option = null;
}

function restoreVolume() {
	sendVolume(preFadeVolume);
}

function check() {
	const endsAt = sleepTimer.endsAt;
	if (endsAt === null) return;
	const left = endsAt - Date.now();
	if (left <= 0) {
		const shouldRestore = fading;
		const level = preFadeVolume;
		fading = false;
		clearInterval(tick);
		tick = undefined;
		sleepTimer.endsAt = null;
		sleepTimer.option = null;
		// Pause first, then restore volume once mpv has silenced output so it never bursts loud.
		const scheduleRestore = () => {
			if (!shouldRestore) return;
			clearTimeout(restoreTimer);
			restoreTimer = setTimeout(() => {
				restoreTimer = undefined;
				sendVolume(level);
			}, 150);
		};
		if (!playback.paused) void api.togglePause().then(scheduleRestore, scheduleRestore);
		else scheduleRestore();
		return;
	}
	if (left > FADE_MS) return;
	if (!fading) {
		fading = true;
		preFadeVolume = playback.volume;
	}
	// Linear is plenty for ten seconds of fade; the volume slider's own ramp (`dragVolume` in
	// player.svelte.ts) exists to mask per-frame mpv gain steps during a *drag*, not this.
	const level = Math.max(0, Math.min(100, Math.round((preFadeVolume * left) / FADE_MS)));
	if (level !== playback.volume) {
		sendVolume(level);
	}
}