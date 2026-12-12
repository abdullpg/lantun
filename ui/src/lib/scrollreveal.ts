// Sections and cards rise in as they scroll into view, one after the next (layout.css,
// `[data-reveal]`). One IntersectionObserver for the whole app: WebKitGTK has no dependable
// scroll-driven animations. `use:scrollReveal` on a container watches its children.
import { motionMs } from '$lib/theme.svelte';

let io: IntersectionObserver | undefined;

function observer(): IntersectionObserver {
	return (io ??= new IntersectionObserver((entries) => {
		let n = 0;
		for (const e of entries) {
			if (!e.isIntersecting) continue;
			const el = e.target as HTMLElement;
			io!.unobserve(el);
			el.style.setProperty('--n', String(Math.min(n++, 7)));
			el.dataset.reveal = 'in';
			// Spent: nothing replays it when the element is moved or shown again.
			setTimeout(() => (el.dataset.reveal = 'done'), 1600);
		}
	}));
}

export function scrollReveal(node: HTMLElement) {
	// Motion off: everything is simply there.
	if (!motionMs(1) || typeof IntersectionObserver === 'undefined') return;
	const watch = (el: Node) => {
		if (!(el instanceof HTMLElement) || el.dataset.reveal) return;
		el.dataset.reveal = 'wait';
		observer().observe(el);
	};
	node.childNodes.forEach(watch);
	const mo = new MutationObserver((records) => records.forEach((r) => r.addedNodes.forEach(watch)));
	mo.observe(node, { childList: true });
	return {
		destroy() {
			mo.disconnect();
			for (const el of node.children) io?.unobserve(el);
		}
	};
}

/** `.tab-stagger` for the first moments only: rows mounted later (a windowed queue scrolling, more
 *  comments arriving) must simply be there. */
export function staggerOnce(node: HTMLElement) {
	node.classList.add('tab-stagger');
	const timer = setTimeout(() => node.classList.remove('tab-stagger'), 1200);
	return { destroy: () => clearTimeout(timer) };
}
