// Marks a sticky header `data-stuck` while rows are passing under it. Only then does it need a
// ground: at rest it lets the cover's light through instead of painting a band across it.
export function markStuck(node: HTMLElement) {
	let root = node.parentElement;
	while (root && !/auto|scroll/.test(getComputedStyle(root).overflowY)) root = root.parentElement;
	const io = new IntersectionObserver(
		([e]) => node.toggleAttribute('data-stuck', e.intersectionRatio < 1 && e.boundingClientRect.top <= (e.rootBounds?.top ?? 0)),
		{ root, rootMargin: '-1px 0px 0px 0px', threshold: [1] }
	);
	io.observe(node);
	return () => io.disconnect();
}
