// Hold Next: ramp the volume down, ask for the next track, and give the volume back once that one
// has started. Given back before, the old track came back loud while the new link was still being
// resolved (crossfade keeps it playing meanwhile).
export const FADE_SKIP_MS = 1200;
const TICK_MS = 50;
/** A load that never reports back must not leave the app silent. */
const GIVE_UP_MS = 30_000;

export interface FadeSkipIo {
	volume(): number;
	setVolume(v: number): void;
	track(): { videoId: string; streamClient: string } | null;
	next(): Promise<unknown>;
	done(): void;
}

/** `stop(true)` puts the volume back, `stop(false)` leaves it: the listener just chose one. */
export function fadeSkip(io: FadeSkipIo): { stop(restoreVolume: boolean): void } {
	const restore = io.volume();
	const song = io.track()?.videoId;
	const startedAt = Date.now();
	// The last few levels sent: the backend echoes each one back, late on a busy page, and only a
	// value that is none of them came from somewhere else (mini player, global hotkey).
	const sent = [restore];
	let waitingSince = 0; // 0 while still ramping
	let sawLoading = false;
	let over = false;

	const stop = (restoreVolume: boolean) => {
		if (over) return;
		over = true;
		clearInterval(timer);
		if (restoreVolume) io.setVolume(restore);
		io.done();
	};

	const timer = setInterval(() => {
		if (!sent.includes(io.volume())) return stop(false);
		const track = io.track();
		// The track changed on its own, or from a click on Next: ours would be a second skip.
		if (!waitingSince && track?.videoId !== song) waitingSince = Date.now();
		if (!waitingSince) {
			const left = FADE_SKIP_MS - (Date.now() - startedAt);
			const level = Math.max(0, Math.round((restore * left) / FADE_SKIP_MS));
			sent.push(level);
			if (sent.length > 6) sent.shift();
			io.setVolume(level);
			if (left > 0) return;
			waitingSince = Date.now();
			// Settling is also the answer when there was no next track to go to. Unless something
			// newer is still loading, which the ticks below wait out.
			const settled = () => {
				if (io.track()?.streamClient !== 'loading') stop(sent.includes(io.volume()));
			};
			io.next().then(settled, settled);
			return;
		}
		if (track?.streamClient === 'loading') sawLoading = true;
		else if (sawLoading || track?.videoId !== song) stop(true);
		if (Date.now() - waitingSince >= GIVE_UP_MS) stop(true);
	}, TICK_MS);

	return { stop };
}
