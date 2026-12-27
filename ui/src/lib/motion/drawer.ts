// The player view and theater mode, coming and going over the app.
//
// Two ways in, each saying where the view belongs: the player view rises from the bar it lives in
// (`rise`), theater settles in from just past its size as the app dims (`dim`). Nothing flies in
// from elsewhere.
//
// One timeline, not a transition plus side animations. Every piece is a Web Animation of the same
// length (`drawertime.ts`), so closing is the same set played backwards, and turning round mid-way
// carries on from where each piece is. The view's owner keeps it mounted until `done(false)`.
// Only `transform` and `opacity` move; nothing reflows (docs/UI-PERFORMANCE.md).
import { appearance, motionMs } from '../theme/theme.svelte';
import { CLOSE_RATE, fit, LAND, partCue, SLIDE, type Cue } from './drawertime';

/** One more thing on the timeline, outside the `data-reveal` parts. Unscaled milliseconds. */
export type Extra = Cue & { el: Element | null; frames: Keyframe[]; easing?: string };

/** The curve of an iOS sheet: quick off the mark, a long soft landing. */
const EASE = 'cubic-bezier(0.32, 0.72, 0, 1)';
const FROM = { rise: 'translateY(56px) scale(0.985)', dim: 'scale(1.035)' };

/** What the view covers fades as it arrives. `gone`: it must also be out of sight once the panel
 *  has landed, for a view that then turns see-through (the player view in the rain). */
export function recede(els: Iterable<Element>, gone = false): Extra[] {
	const frames = gone
		? [{ opacity: 1 }, { opacity: 0.4, offset: LAND / (LAND + 1) }, { opacity: 0 }]
		: [{ opacity: 1 }, { opacity: 0 }];
	return [...els].map((el) => ({ el, frames, delay: 0, duration: gone ? LAND + 1 : SLIDE }));
}

/** Parts are marked `data-reveal="<turn>"`, and should be elements that live as long as the view
 *  does, not keyed or late ones. Each rises the same short way, in turn (full motion only). */
export function drawer(
	panel: HTMLElement,
	{ enter, extras, done }: { enter: keyof typeof FROM; extras?: () => Extra[]; done: (open: boolean) => void }
) {
	let anims: Animation[] = [];
	let total = 0;
	let open: boolean | undefined;
	let started = false;
	let dead = false;
	let frame = 0;

	// What is scaled gets its own layer for the ride, so its glass is not redrawn every frame.
	let lifted: HTMLElement[] = [];
	function cancel() {
		for (const a of anims) a.cancel();
		anims = [];
		for (const el of lifted) el.style.willChange = '';
		lifted = [];
	}
	const now = () => Number(anims[0]?.currentTime ?? 0);
	const arrived = () => (open ? now() >= total - 1 : now() <= 1);

	/** Read from the DOM as it is now, held paused at one end. */
	function build(atEnd: boolean) {
		cancel();
		const full = appearance.motion === 'full';
		const from = full ? FROM[enter] : 'none';
		const list: Extra[] = [
			{ el: panel, frames: [{ transform: from }, { transform: 'none' }], delay: 0, duration: SLIDE, easing: EASE },
			{ el: panel, frames: [{ opacity: 0 }, { opacity: 1 }], delay: 0, duration: SLIDE * 0.55 }
		];
		if (full)
			for (const el of panel.querySelectorAll<HTMLElement>('[data-reveal]'))
				list.push({
					el,
					frames: [{ opacity: 0, transform: 'translateY(14px)' }, {}],
					...partCue(Number(el.dataset.reveal)),
					easing: EASE
				});
		list.push(...(extras?.() ?? []));
		const fitted = fit(
			list
				.filter((p) => p.el)
				.map((p) => ({ ...p, delay: motionMs(p.delay), duration: motionMs(p.duration) }))
		);
		total = fitted.total;
		lifted = fitted.cues.filter((c) => (c.frames[0] as Keyframe).transform).map((c) => c.el as HTMLElement);
		for (const el of lifted) el.style.willChange = 'transform, opacity';
		anims = fitted.cues.map(({ el, frames, delay, duration, endDelay, easing }) => {
			const a = el!.animate(frames, { delay, duration, endDelay, easing, fill: 'both' });
			a.pause();
			a.currentTime = atEnd ? total : 0;
			return a;
		});
		// The panel's: all are one length and turn together. A finish queued before a turn is stale.
		anims[0].onfinish = () => arrived() && settle();
	}

	function settle() {
		// Open is the page's own look, so let go of it. Closed stays held until the view is removed.
		if (open) cancel();
		done(open!);
	}

	function run() {
		if (!anims.length) return;
		if (arrived()) return settle();
		if (!started) return;
		for (const a of anims) {
			a.updatePlaybackRate(open ? 1 : -CLOSE_RATE);
			a.play();
		}
	}

	return {
		set(next: boolean) {
			if (next === open) return;
			open = next;
			// Motion off, or the OS asks for less of it.
			if (!motionMs(1)) {
				cancel();
				queueMicrotask(() => !dead && open === next && done(next));
				return;
			}
			// Nothing running: the view is at rest at the other end.
			if (!anims.length) build(!next);
			run();
		},
		/** Start moving once `ready` (or 300 ms, whichever is first) and two frames have passed: what
		 *  was just mounted gets laid out before the first moving frame instead of eating into it. */
		begin(ready: Promise<unknown> = Promise.resolve()) {
			const late = new Promise((r) => setTimeout(r, 300));
			void Promise.race([ready, late]).then(() => {
				if (dead) return;
				frame = requestAnimationFrame(() => {
					frame = requestAnimationFrame(() => {
						started = true;
						// Read again: the window may have changed size, and with it what is on screen.
						if (open && anims.length && now() <= 1) build(false);
						run();
					});
				});
			});
		},
		destroy() {
			dead = true;
			cancelAnimationFrame(frame);
			cancel();
		}
	};
}
