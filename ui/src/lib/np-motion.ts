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

/** The last open or close. Cancelled first: its held end frames would outlive a reopen mid-fold. */
let running: Animation[] = [];

/** Only `transform` and `opacity` move: the compositor plays those without repainting the view. */
export function unfold(node: Element, { ms, closing = false }: { ms: number; closing?: boolean }) {
	// Deferred: on the way out the stage is only back in the DOM a microtask later.
	return (): TransitionConfig => {
		const box = stageBox();
		for (const a of running) a.cancel();
		running = [];
		if (!ms) return { duration: 0 };
		const run = (el: Element | null | undefined, frames: Keyframe[], options: KeyframeAnimationOptions) => {
			if (el) running.push(el.animate(frames, { easing: EASE, ...options }));
		};
		/** Between `away` and where the element sits, in the direction the view is going. */
		const play = (el: Element | null, away: Keyframe) => {
			const here: Keyframe = { transformOrigin: away.transformOrigin ?? '50% 50%', transform: 'none' };
			run(el, closing ? [here, away] : [away, here], { duration: ms, fill: closing ? 'forwards' : 'backwards' });
		};
		/** Fades and moves from `hidden`: late and in turn on the way in, first and quickly on the way out. */
		const stagger = (els: Iterable<Element>, hidden: Keyframe, from: number) => {
			let i = 0;
			for (const el of els) {
				// No second keyframe: it runs to whatever the element's own style says.
				if (closing) run(el, [{}, hidden], { duration: ms * 0.4, delay: i * 20, fill: 'forwards' });
				else run(el, [hidden, {}], { duration: ms * 0.7, delay: ms * from + i * 45, fill: 'backwards' });
				i++;
			}
		};

		// The cover is the same object on both sides: it flies between its two places.
		const big = node.querySelector<HTMLElement>('[data-np-cover]');
		const at = big?.getBoundingClientRect();
		if (big && box?.cover && at?.width) {
			const small = box.cover;
			// A paused cover sits in a scaled-down parent, where a local pixel is less than a screen one.
			const k = at.width / (big.offsetWidth || at.width);
			play(big, { transformOrigin: '0 0', transform: `translate(${(small.x - at.x) / k}px, ${(small.y - at.y) / k}px) scale(${small.width / at.width})` });
		}
		play(node.querySelector('[data-np-side]'), { transform: 'translateX(48px)' });
		play(node.querySelector('[data-deck]'), { transform: 'translateY(32px)' });

		// The record stays behind the sleeve until the sleeve has landed, and ducks back before it leaves.
		stagger(node.querySelectorAll('.stage-vinyl'), { opacity: 0, translate: '-3.5rem 0' }, 0.6);
		// Title, buttons and controls rise one after another; the cover's glow only fades.
		stagger(node.querySelectorAll('[data-np-row], [data-deck] > *'), { opacity: 0, translate: '0 16px' }, 0.3);
		stagger(node.querySelectorAll('[data-np-glow]'), { opacity: 0 }, 0.45);

		// The words are built after the view has landed, so they only travel on the way out.
		const words = closing ? node.querySelector('[data-np-lyrics] [data-lyrics-scroll]') : null;
		const spot = words?.getBoundingClientRect();
		if (box?.lyrics && spot?.width) {
			const dx = box.lyrics.x + box.lyrics.width / 2 - (spot.x + spot.width / 2);
			const dy = box.lyrics.y + box.lyrics.height / 2 - (spot.y + spot.height / 2);
			play(words, { transform: `translate(${dx}px, ${dy}px) scale(${Math.min(1, box.lyrics.width / spot.width) * 0.8})` });
		}

		// Folding away: the stage is already back underneath. Its sleeve waits for the flying one (two
		// of the same cover showed at once), then the record and the rest of the panel come in.
		const stage = closing ? document.querySelector('[data-stage]') : null;
		if (stage) {
			if (box?.cover && at?.width)
				// Back before the view starts to fade (past 0.72 of the way out): held to the very end, the
				// flying cover had faded with nothing under it, and the sleeve blinked in afterwards.
				run(stage.querySelector('[data-stage-cover]'), [{ opacity: 0 }, { opacity: 0, offset: 0.6 }, { opacity: 1, offset: 0.75 }, { opacity: 1 }], { duration: ms, easing: 'linear' });
			run(stage.querySelector('.stage-vinyl'), [{ opacity: 0, translate: '-3.5rem 0' }, {}], { duration: ms * 0.8, delay: ms * 0.85, fill: 'backwards' });
			let row = 0;
			for (const el of stage.children)
				if (!el.matches('[data-stage-cover]') && !el.querySelector('[data-stage-cover]'))
					run(el, [{ opacity: 0, translate: '0 12px' }, {}], { duration: ms * 0.7, delay: ms * 0.45 + row++ * 45, fill: 'backwards' });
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
