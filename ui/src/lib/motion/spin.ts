// The record: one turn every 12 s, easing up to speed on play and coasting to a stop on pause.
// The speed is ramped on a running animation, so the disc never jumps. `transform`, so the fold's
// own `rotate` and `translate` add to it instead of fighting it. This only turns it: where the record
// sits follows playback alone (`data-spinning` in the markup), since tying that to the window's
// visibility made it slide out again after every restore.
import { motionMs } from '../theme/theme.svelte';

export function spin(node: HTMLElement, playing: boolean) {
	const timing = { duration: 12000, iterations: Infinity };
	// The disc one way, its sheen (`::after`) the other at the same speed: the light stands still.
	const turns = [
		node.animate([{ transform: 'rotate(0turn)' }, { transform: 'rotate(1turn)' }], timing),
		node.animate([{ transform: 'rotate(0turn)' }, { transform: 'rotate(-1turn)' }], { ...timing, pseudoElement: '::after' })
	];
	for (const turn of turns) turn.pause();
	let rate = 0;
	let frame = 0;

	function set(on: boolean) {
		cancelAnimationFrame(frame);
		const target = on && motionMs(1000) ? 1 : 0;
		const from = rate;
		const ms = target ? 900 : 400;
		let start: number | undefined;
		if (target) for (const turn of turns) turn.play();
		const step = (now: number) => {
			start ??= now;
			const k = Math.min(1, (now - start) / ms);
			rate = from + (target - from) * k;
			for (const turn of turns) turn.updatePlaybackRate(rate);
			if (k < 1) frame = requestAnimationFrame(step);
			else if (!target) for (const turn of turns) turn.pause();
		};
		frame = requestAnimationFrame(step);
	}
	set(playing);

	return {
		update: set,
		destroy() {
			cancelAnimationFrame(frame);
			for (const turn of turns) turn.cancel();
		}
	};
}

/** The record ducks behind the sleeve while the covers change hands, then comes back out. */
export function tuck(node: HTMLElement, id: string | undefined) {
	return {
		update(next: string | undefined) {
			const ms = motionMs(650);
			if (id && next && next !== id && ms)
				node.animate(
					[{ translate: '0 0' }, { translate: '-3.5rem 0', offset: 0.28 }, { translate: '-3.5rem 0', offset: 0.5 }, { translate: '0 0' }],
					// Added to where the record already sits, out or tucked in.
					{ duration: ms, easing: 'cubic-bezier(0.22, 1, 0.36, 1)', composite: 'add' }
				);
			id = next;
		}
	};
}
