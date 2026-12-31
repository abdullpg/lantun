// A theme or colour change spreads out from the button that asked for it, with a ring of light on
// its edge (View Transitions; an engine without them, or Motion off, just changes).
import { tick } from 'svelte';
import { motionMs } from '../theme/theme.svelte';

export function reveal(e: MouseEvent, change: () => unknown): void {
	const ms = motionMs(750);
	if (!ms || !document.startViewTransition) return void change();
	// A keyboard press has no pointer position: the button's middle stands in.
	const box = (e.currentTarget as Element | null)?.getBoundingClientRect();
	const x = e.clientX || (box ? box.left + box.width / 2 : innerWidth / 2);
	const y = e.clientY || (box ? box.top + box.height / 2 : innerHeight / 2);
	const end = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y)) + 80;
	const root = document.documentElement;
	const ring = document.createElement('div');
	ring.className = 'theme-ring';
	ring.style.setProperty('--x', `${x}px`);
	ring.style.setProperty('--y', `${y}px`);
	root.dataset.themeReveal = '';
	const transition = document.startViewTransition(async () => {
		await change();
		await tick();
		document.body.append(ring);
	});
	transition.ready
		.then(() => {
			const timing = { duration: ms, easing: 'cubic-bezier(0.4, 0, 0.2, 1)', fill: 'forwards' } as const;
			root.animate(
				{ clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${end}px at ${x}px ${y}px)`] },
				{ ...timing, pseudoElement: '::view-transition-new(root)' }
			);
			ring.animate({ '--r': ['0px', `${end}px`], opacity: [1, 1, 0] }, timing);
		})
		.catch(() => {});
	void transition.finished
		.catch(() => {})
		.finally(() => {
			ring.remove();
			delete root.dataset.themeReveal;
		});
}