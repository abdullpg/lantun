// Light that leads the eye: a lamp that goes where the sung word is, the dark closing in round it,
// shafts from above that swing to it, and a burst of over-exposure when the song turns a corner.
// Only `translate`, `rotate`, `scale` and `opacity` ever change.

export function lamp(root: HTMLElement) {
	const [spot, shafts, flash] = [...root.children] as HTMLElement[];
	return {
		/** Turn everything to this word. `held` is a note the singer stays on. */
		aim(word: HTMLElement, held: boolean) {
			const all = root.getBoundingClientRect();
			const at = word.getBoundingClientRect();
			if (!all.width || !at.width) return;
			// Kept on the stage: a word still off it (the camera has yet to travel) would drag the edge
			// of the dark sheet into view.
			const x = Math.max(0, Math.min(all.width, at.x + at.width / 2 - all.x));
			const y = Math.max(0, Math.min(all.height, at.y + at.height / 2 - all.y));
			spot.style.translate = `${x}px ${y}px`;
			spot.style.scale = held ? '1.3' : '1';
			// The shafts hang from above the frame: turned so that they fall on the word.
			shafts.style.rotate = `${(Math.atan2(all.width / 2 - x, y + all.height * 0.3) * 180) / Math.PI}deg`;
		},
		/** Over-exposed for a breath, then the picture comes back. */
		burst(strength: number) {
			flash.animate([{ opacity: strength }, { opacity: strength * 0.35, offset: 0.3 }, { opacity: 0 }], { duration: 900, easing: 'ease-out' });
		}
	};
}
