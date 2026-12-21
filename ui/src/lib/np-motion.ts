// The player view opening out of the stage and folding back into it: it fades while the cover, the
// side column and the controls move into place. With no stage to start from it simply fades.
import type { TransitionConfig } from 'svelte/transition';
import { cubicIn, quintOut } from 'svelte/easing';

/** Where the stage was when the view opened: on the way out it is not back in the DOM yet. */
let home: { panel: DOMRect; cover?: DOMRect; lyrics?: DOMRect; w: number; h: number } | null = null;

function stageBox() {
	const panel = document.querySelector('[data-stage]')?.getBoundingClientRect();
	if (panel) {
		const cover = document.querySelector('[data-stage-cover]')?.getBoundingClientRect();
		const lyrics = document.querySelector('[data-stage] [data-lyrics-scroll]')?.getBoundingClientRect();
		home = { panel, cover, lyrics, w: innerWidth, h: innerHeight };
	}
	// A window resized since then makes the old place wrong: fade instead.
	return home && home.w === innerWidth && home.h === innerHeight ? home : null;
}

const EASE = 'cubic-bezier(0.22, 1, 0.36, 1)';

/** Only `transform` and `opacity` move: the compositor plays those without repainting the view. */
export function unfold(node: Element, { ms, closing = false }: { ms: number; closing?: boolean }) {
	// Deferred: on the way out the stage is only back in the DOM a microtask later.
	return (): TransitionConfig => {
		const box = stageBox();
		if (!ms) return { duration: 0 };
		const play = (el: Element | null, away: Keyframe) => {
			const here: Keyframe = { transformOrigin: away.transformOrigin ?? '50% 50%', transform: 'none' };
			el?.animate(closing ? [here, away] : [away, here], { duration: ms, easing: EASE, fill: closing ? 'forwards' : 'backwards' });
		};

		// The cover is the same object on both sides: it flies between its two places.
		const big = node.querySelector('[data-np-cover]');
		const at = big?.getBoundingClientRect();
		if (box?.cover && at?.width) {
			const small = box.cover;
			play(big, { transformOrigin: '0 0', transform: `translate(${small.x - at.x}px, ${small.y - at.y}px) scale(${small.width / at.width})` });
		}
		play(node.querySelector('[data-np-side]'), { transform: 'translateX(48px)' });
		play(node.querySelector('[data-deck]'), { transform: 'translateY(32px)' });
		// The words are built after the view has landed, so they only travel on the way out.
		const words = closing ? node.querySelector('[data-np-lyrics] [data-lyrics-scroll]') : null;
		const spot = words?.getBoundingClientRect();
		if (box?.lyrics && spot?.width) {
			const dx = box.lyrics.x + box.lyrics.width / 2 - (spot.x + spot.width / 2);
			const dy = box.lyrics.y + box.lyrics.height / 2 - (spot.y + spot.height / 2);
			play(words, { transform: `translate(${dx}px, ${dy}px) scale(${Math.min(1, box.lyrics.width / spot.width) * 0.8})` });
		}

		return {
			duration: ms,
			// An outro runs t backwards: ease-out either way, but closing keeps the view solid while
			// the cover is still on its way home.
			easing: closing ? cubicIn : quintOut,
			css: (t) => `opacity: ${Math.min(1, t * 1.6)}`
		};
	};
}
