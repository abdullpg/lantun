// The motion of what follows the music, as plain functions of time (never of frames), so it looks
// the same at 30, 60 or 144 Hz and through a dropped frame.

/** The shortest gap between two draws for an even 30 fps: every second frame at 60 Hz. Under 33 ms,
 *  since a frame's timestamp jitters around its slot. */
export const FRAME = 1000 / 30 - 4;

/** `v` after `dt` ms of chasing `target`: quick up (attack), slow down (release), never past it. */
export function follow(v: number, target: number, dt: number): number {
	const tau = target > v ? 40 : 180;
	return v + (target - v) * (1 - Math.exp(-dt / tau));
}

/** One soft hop, `ms` after its start: 0 up to 1 (at `peak` ms) and settling back to 0, with no
 *  rebound under the line. A critically damped spring that was given a push. */
export function hop(ms: number, peak = 120): number {
	if (ms <= 0 || ms >= peak * 7) return 0;
	const x = ms / peak;
	return x * Math.exp(1 - x);
}
