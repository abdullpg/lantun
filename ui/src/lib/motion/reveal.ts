// Sections rise into place the first time they are scrolled to. One observer for the whole page,
// attached to <main>. Nothing is hidden ahead of time, so a section can never be left invisible;
// the animation starts just below the fold, so none is seen in place first and then jumping back.
import { appearance, motionMs } from '../theme/theme.svelte';

export function revealSections(root: HTMLElement) {
	const seen = new WeakSet<Element>();
	const fresh = new WeakSet<Element>();
	// Observed and not yet scrolled to. The observer holds these strongly, and one left behind by a
	// page that was navigated away from keeps that whole page in memory.
	const waiting = new Set<Element>();
	const onEntries = (entries: IntersectionObserverEntry[]) => {
		for (const { target, isIntersecting, boundingClientRect, rootBounds } of entries) {
			// What is on screen when it first appears is part of the page arriving, not of a scroll.
			const first = !fresh.has(target);
			fresh.add(target);
			if (!isIntersecting) continue;
			io.unobserve(target);
			waiting.delete(target);
			const ms = motionMs(240);
			// From below only: scrolling back up over something must not replay it.
			if (first || !ms || appearance.motion !== 'full' || boundingClientRect.top < (rootBounds?.top ?? 0)) continue;
			target.animate([{ opacity: 0, translate: '0 12px' }, {}], {
				duration: ms,
				easing: 'cubic-bezier(0.22, 1, 0.36, 1)'
			});
		}
	};
	const io = new IntersectionObserver(onEntries, { root, rootMargin: '0px 0px 160px 0px' });
	const scan = () => {
		for (const el of waiting) {
			if (el.isConnected) continue;
			io.unobserve(el);
			waiting.delete(el);
			seen.delete(el);
		}
		for (const el of root.querySelectorAll('section')) {
			if (!seen.has(el)) {
				seen.add(el);
				waiting.add(el);
				io.observe(el);
			}
		}
	};
	// Pages fill in as their data lands; batch the rescans to one a frame.
	let raf = 0;
	const mo = new MutationObserver(() => (raf ||= requestAnimationFrame(() => ((raf = 0), scan()))));
	mo.observe(root, { childList: true, subtree: true });
	scan();
	return () => {
		cancelAnimationFrame(raf);
		mo.disconnect();
		io.disconnect();
	};
}
