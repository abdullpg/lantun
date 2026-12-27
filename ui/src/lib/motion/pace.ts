/** One animation frame, no sooner than `gap` ms from now; 0 is the next one. The page sleeps in
 *  between. Asking for every refresh and returning early instead still makes the browser build a
 *  frame each time, restyling whatever else is animating: 144 times a second on a 144 Hz screen.
 *  Returns its cancel. */
export function frameAfter(gap: number, run: (now: number) => void): () => void {
	let frame = 0;
	const ask = () => (frame = requestAnimationFrame(run));
	// 8 ms early, so a 60 Hz screen lands on the refresh wanted rather than the one after it.
	const timer = gap > 8 ? setTimeout(ask, gap - 8) : (ask(), undefined);
	return () => {
		clearTimeout(timer);
		cancelAnimationFrame(frame);
	};
}
