// "The reader is scrolling something right now": on from any scroll event (wheel, touchpad coast,
// scrollbar drag), off 150 ms after the last. The things that only decorate (the spectrum canvas,
// the seek wave, the sweep clock under the cover) skip their frame while it is on, so a scroll in
// the queue or the lyrics does not share its frame with them. The app's own jumps do not count
// (`selfScroll`): the lyrics move once a line, and that froze the decorations at every line.
// A plain flag, not state: nobody re-renders for it, they read it when their own tick comes. One
// passive capture listener (scroll does not bubble).
let last = -Infinity;
const own = new WeakMap<object, number>();

/** Call when moving `box` to `top` from code: the scroll event it fires is not the reader's. A box
 *  the reader has moved since lands elsewhere, so that event still counts. */
export const selfScroll = (box: object, top: number) => void own.set(box, top);

export function noteScroll(e: { target: unknown }) {
	const box = e.target as { scrollTop?: number };
	const top = own.get(box);
	if (top !== undefined) {
		own.delete(box);
		if (Math.abs((box.scrollTop ?? 0) - top) < 2) return;
	}
	last = performance.now();
}

if (typeof document !== 'undefined') {
	document.addEventListener('scroll', noteScroll, { capture: true, passive: true });
}

export const scrolling = () => performance.now() - last < 150;
