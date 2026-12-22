// Sections and cards rise in as they scroll into view, one after the next (layout.css,
// `[data-reveal]`). One IntersectionObserver for the whole app: WebKitGTK has no dependable
// scroll-driven animations. `use:scrollReveal` on a container watches its children.
import { motionMs } from '$lib/theme.svelte';

let io: IntersectionObserver | undefined;
/** Elements the observer has reported on at least once. */
const reported = new WeakSet<Element>();

function sliding(el: Element): boolean {
	for (let a = el.parentElement; a; a = a.parentElement)
		if (a.matches('.tab-in, [data-slot="tabs-content"]') && a.getAnimations().length) return true;
	return false;
}

function observer(): IntersectionObserver {
	return (io ??= new IntersectionObserver((entries) => {
		let n = 0;
		for (const e of entries) {
			const el = e.target as HTMLElement;
			const first = !reported.has(el);
			reported.add(el);
			if (!e.isIntersecting) continue;
			io!.unobserve(el);
			el.style.setProperty('--n', String(Math.min(n++, 7)));
			// Already on screen inside a tab that is sliding in: the slide is its entrance.
			if (sliding(el)) {
				el.dataset.reveal = 'done';
				continue;
			}
			// On screen as soon as it was built: it arrives with the page, as one. Only what is
			// scrolled to rises piece by piece.
			el.dataset.reveal = first ? 'first' : 'in';
			// Spent: nothing replays it when the element is moved or shown again.
			setTimeout(() => (el.dataset.reveal = 'done'), 1600);
		}
	}, { rootMargin: '0px 0px -24px 0px' }));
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
