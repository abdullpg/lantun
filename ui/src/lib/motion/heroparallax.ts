import { motionMs } from '../theme/theme.svelte';

// The hero picture falls behind the page as it scrolls, and `shown(false)` says the hero has left,
// so a compact bar can take its place.
export function heroParallax(node: HTMLElement, shown: (visible: boolean) => void) {
	const scroller = node.closest<HTMLElement>('[data-app-main]');
	const picture = node.querySelector<HTMLElement>('[data-parallax]');
	let frame = 0;
	const paint = () => {
		frame = 0;
		if (picture && motionMs(1))
			picture.style.translate = `0 ${Math.min(scroller?.scrollTop ?? 0, node.offsetHeight) * 0.35}px`;
	};
	const onScroll = () => (frame ||= requestAnimationFrame(paint));
	scroller?.addEventListener('scroll', onScroll, { passive: true });
	const seen = new IntersectionObserver(([e]) => shown(e.isIntersecting), { root: scroller });
	seen.observe(node);
	return {
		destroy() {
			cancelAnimationFrame(frame);
			scroller?.removeEventListener('scroll', onScroll);
			seen.disconnect();
		}
	};
}