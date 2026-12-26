// A popup whose content grows or shrinks moves to its new place instead of jumping there.

/**
 * A duration under the Motion setting, read off the page: the theme module (motionMs) cannot be
 * loaded by the self-checks that import menu.ts.
 */
export function pace(ms: number): number {
	const motion = document.documentElement.dataset.motion;
	if (motion === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches) return 0;
	return motion === 'calm' ? Math.round(ms * 0.6) : ms;
}

/**
 * `from` is how far below its new top the popup was, `more` how many pixels of height it gained:
 * those are uncovered as it travels. Negative outsets keep the shadow while the clip is on.
 */
export function glide(el: HTMLElement, from: number, more: number): void {
	const duration = pace(380);
	if (!duration) return;
	const round = getComputedStyle(el).borderRadius;
	const clip = (bottom: string) => `inset(-48px -48px ${bottom} -48px round ${round})`;
	el.animate(
		[
			{ translate: `0 ${from}px`, clipPath: clip(more > 0 ? `${more}px` : '-48px') },
			{ translate: '0 0', clipPath: clip('-48px') }
		],
		// `add`: a centred dialog already holds a translate of its own.
		{ duration, easing: 'cubic-bezier(0.32, 0.72, 0, 1)', composite: 'add' }
	);
}

/** For a popup centred on the screen: its top edge moves by half of what its height changes. */
export function glideCentred(el: HTMLElement): () => void {
	let height = el.offsetHeight;
	const resized = new ResizeObserver(() => {
		const change = el.offsetHeight - height;
		height = el.offsetHeight;
		// The first measure of a popup still filling in is not a change to show.
		if (change && height - change > 0) glide(el, change / 2, Math.max(0, change));
	});
	resized.observe(el);
	return () => resized.disconnect();
}
