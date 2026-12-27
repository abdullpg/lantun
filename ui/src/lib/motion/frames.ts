import { appearance } from '$lib/theme/theme.svelte';
import { frameAfter } from './pace';

/** A frame loop for steady decoration (the lyric sweep): 30 a second, or every display frame with
 *  "Smooth animation" on. Returns its stop. Each presented frame costs CPU on Linux whatever is in
 *  it (docs/UI-PERFORMANCE.md). */
export function frames(tick: () => void): () => void {
	let cancel: () => void;
	const loop = () => {
		cancel = frameAfter(appearance.smoothFrames ? 0 : 1000 / 30, loop);
		tick();
	};
	cancel = frameAfter(0, loop);
	return () => cancel();
}
