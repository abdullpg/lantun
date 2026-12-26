// A view that grows out of the pointer (or the app's mark, `origin.ts`), then fills, while what it
// covers is drawn into the same spot: the player view and theater mode.
//
// One timeline, not a transition plus side animations. Every piece is a Web Animation of the same
// length (`drawertime.ts`), so closing is the same set played backwards, and turning round mid-way
// carries on from where each piece is. The view's owner keeps it mounted until `done(false)`.
// `transform`, `opacity` and the panel's rounding (`clip-path`) move; nothing reflows
// (docs/UI-PERFORMANCE.md).
import { appearance, motionMs } from '../theme/theme.svelte';
import { CLOSE_RATE, fit, LAND, partCue, SLIDE, type Cue } from './drawertime';
import { originIn, spot, type Spot } from '../system/origin';

/** One more thing on the timeline, outside the `data-reveal` parts. Unscaled milliseconds. */
export type Extra = Cue & { el: Element | null; frames: Keyframe[]; easing?: string };

const GROW = 'cubic-bezier(0.22, 0.9, 0.24, 1)';
const PULL = 'cubic-bezier(0.55, 0, 0.2, 1)';
const RISE = 'cubic-bezier(0.22, 1, 0.36, 1)';
/** A little past and back: the cover settling. */
const SPRING = 'cubic-bezier(0.34, 1.3, 0.64, 1)';

/** Depth (full motion only): what the view covers is drawn into the spot the view grows from,
 *  dimming as it goes. `gone`: it must also be out of sight once the panel has landed, for a view
 *  that then turns see-through (the player view in the rain). */
export function recede(els: Iterable<Element>, at: Spot, gone = false): Extra[] {
	const deep = appearance.motion === 'full';
	return [...els].flatMap((el): Extra[] => {
		const dim = gone
			? [{ opacity: 1 }, { opacity: deep ? 0.4 : 1, offset: LAND / (LAND + 1) }, { opacity: 0 }]
			: [{ opacity: 1 }, { opacity: 0 }];
		const fade = { el, frames: dim, delay: 0, duration: gone ? LAND + 1 : SLIDE };
		if (!deep) return gone ? [fade] : [];
		const transformOrigin = originIn(at, el.getBoundingClientRect());
		return [
			{ el, frames: [{ transformOrigin, transform: 'none' }, { transformOrigin, transform: 'scale(0.55)' }], delay: 0, duration: SLIDE, easing: PULL },
			fade
		];
	});
}

/** A ring of light that leaves the spot as the view does. Sized small and scaled up: a layer the
 *  size of the window, drawn once. */
function ripple(at: Spot): HTMLElement {
	const ring = document.createElement('div');
	ring.setAttribute('aria-hidden', 'true');
	ring.className = 'grow-ring';
	ring.style.left = `${at.x * innerWidth}px`;
	ring.style.top = `${at.y * innerHeight}px`;
	document.body.append(ring);
	return ring;
}

/** Parts are marked `data-reveal="<turn>"`, and should be elements that live as long as the view
 *  does, not keyed or late ones. `data-reveal-from`: the transform a part arrives from (at full
 *  motion; calm only rises a little). `data-reveal-spring`: it overshoots and settles. */
export function drawer(
	panel: HTMLElement,
	{ extras, done }: { extras?: (at: Spot) => Extra[]; done: (open: boolean) => void }
) {
	// Taken as it opens, and kept: it closes back into the place it came from.
	let at: Spot | undefined;
	let ring: HTMLElement | undefined;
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
		ring?.remove();
		ring = undefined;
	}
	const now = () => Number(anims[0]?.currentTime ?? 0);
	const arrived = () => (open ? now() >= total - 1 : now() <= 1);

	/** Read from the DOM as it is now, held paused at one end. */
	function build(atEnd: boolean) {
		cancel();
		const full = appearance.motion === 'full';
		const here = (at ??= spot());
		const transformOrigin = originIn(here, panel.getBoundingClientRect());
		const small = full ? 'scale(0.06)' : 'scale(0.92)';
		const list: Extra[] = [
			{ el: panel, frames: [{ transformOrigin, transform: small }, { transformOrigin, transform: 'scale(1)' }], delay: 0, duration: SLIDE, easing: GROW },
			// There at once, so the growing is seen rather than a fade.
			{ el: panel, frames: [{ opacity: 0 }, { opacity: 1 }], delay: 0, duration: full ? SLIDE * 0.22 : SLIDE * 0.6 }
		];
		if (full) {
			// A disc as it leaves the spot, a window by the time it arrives.
			list.push({
				el: panel,
				frames: [{ clipPath: 'inset(0 round 50%)' }, { clipPath: 'inset(0 round 12%)', offset: 0.55 }, { clipPath: 'inset(0 round 0%)' }],
				delay: 0,
				duration: SLIDE,
				easing: GROW
			});
			ring = ripple(here);
			list.push({
				el: ring,
				frames: [
					{ transform: 'translate(-50%, -50%) scale(0)', opacity: 1 },
					{ transform: `translate(-50%, -50%) scale(${(Math.hypot(innerWidth, innerHeight) * 2) / 600})`, opacity: 0 }
				],
				delay: 0,
				duration: SLIDE,
				easing: RISE
			});
		}
		for (const el of panel.querySelectorAll<HTMLElement>('[data-reveal]'))
			list.push({
				el,
				frames: [{ opacity: 0, transform: (full && el.dataset.revealFrom) || 'translateY(12px)' }, {}],
				...partCue(Number(el.dataset.reveal)),
				easing: full && 'revealSpring' in el.dataset ? SPRING : RISE
			});
		list.push(...(extras?.(here) ?? []));
		const fitted = fit(
			list
				.filter((p) => p.el)
				.map((p) => ({ ...p, delay: motionMs(p.delay), duration: motionMs(p.duration) }))
		);
		total = fitted.total;
		lifted = fitted.cues.filter((c) => (c.frames[0] as Keyframe).transformOrigin).map((c) => c.el as HTMLElement);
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
			// From where the pointer is now, unless it is still on its way and only turns round.
			if (next && !anims.length) at = spot();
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
