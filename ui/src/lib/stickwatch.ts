/** Attach to a 1px line just above a sticky row: `on(true)` once the row is about to pin. An
 *  observer, so scrolling costs nothing; armed 32px early so a background is in by the time it does. */
export function stickWatch(on: (stuck: boolean) => void) {
	return (node: HTMLElement) => {
		const io = new IntersectionObserver(
			([e]) => on(!e.isIntersecting && e.boundingClientRect.top < (e.rootBounds?.top ?? 0)),
			{ root: node.closest('main'), rootMargin: '-32px 0px 0px 0px' }
		);
		io.observe(node);
		return () => io.disconnect();
	};
}
