// "Something on the page is scrolling right now": on from any scroll event (wheel, touchpad coast,
// scrollbar drag, a glide's own jump), off 150 ms after the last. The things that only decorate
// (the spectrum canvas, the seek wave, the sweep clock under the cover) skip their frame while it
// is on, so a scroll in the queue or the lyrics does not share its frame with them. A plain flag,
// not state: nobody re-renders for it, they read it when their own tick comes. One passive capture
// listener (scroll does not bubble) that only stores a timestamp.
let last = 0;
if (typeof document !== 'undefined') {
	document.addEventListener('scroll', () => (last = performance.now()), {
		capture: true,
		passive: true
	});
}

export const scrolling = () => performance.now() - last < 150;
