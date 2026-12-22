// The record: one turn every 12 s, easing up to speed on play and coasting to a stop on pause.
// The speed is ramped on a running animation, so the disc never jumps. `transform`, so the fold's
// own `rotate` and `translate` add to it instead of fighting it. This only turns it: where the record
// sits follows playback alone (`data-spinning` in the markup), since tying that to the window's
// visibility made it slide out again after every restore.
import { motionMs } from './theme.svelte';

export function spin(node: HTMLElement, playing: boolean) {
	const turn = node.animate([{ transform: 'rotate(0turn)' }, { transform: 'rotate(1turn)' }], {
		duration: 12000,
		iterations: Infinity
	});
	turn.pause();
	let rate = 0;
	let frame = 0;

	function set(on: boolean) {
		cancelAnimationFrame(frame);
		const target = on && motionMs(1000) ? 1 : 0;
		const from = rate;
		const ms = target ? 900 : 400;
		let start: number | undefined;
		if (target) turn.play();
		const step = (now: number) => {
			start ??= now;
			const k = Math.min(1, (now - start) / ms);
			rate = from + (target - from) * k;
			turn.updatePlaybackRate(rate);
			if (k < 1) frame = requestAnimationFrame(step);
			else if (!target) turn.pause();
		};
		frame = requestAnimationFrame(step);
	}
	set(playing);

	return {
		update: set,
		destroy() {
			cancelAnimationFrame(frame);
			turn.cancel();
		}
	};
}
