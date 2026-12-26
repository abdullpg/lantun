import { appearance } from '$lib/theme/theme.svelte';

/** A frame loop for steady decoration (the lyric sweep): 30 a second, or every display frame with
 *  "Smooth animation" on. Returns its stop. Each presented frame costs CPU on Linux whatever is in
 *  it (docs/UI-PERFORMANCE.md). */
export function frames(tick: () => void): () => void {
	let last = 0;
	let frame = requestAnimationFrame(function loop(now) {
		frame = requestAnimationFrame(loop);
		// 30, not 33.3: frames land a hair early, and that would skip to every third.
		if (!appearance.smoothFrames && now - last < 30) return;
		last = now;
		tick();
	});
	return () => cancelAnimationFrame(frame);
}
