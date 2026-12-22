// Swipe a track row sideways, with two fingers on a touchpad or one on a touchscreen: right adds it
// to the queue, left likes it. It acts on release, so sliding back cancels. The mouse is left alone,
// since dragging a row with it already means something else. Look: `[data-swipe]` in layout.css.

/** Travel that arms the action, and the furthest the row is drawn. */
export const ARM_PX = 72;
const MAX_PX = 96;

export type SwipeActions = { off?: boolean; right?: () => void; left?: () => void };

/** How far the row may sit for a travel of `x`: nowhere on a side with no action. */
export function clampSwipe(x: number, a: SwipeActions): number {
	if (a.off || (x > 0 && !a.right) || (x < 0 && !a.left)) return 0;
	return Math.max(-MAX_PX, Math.min(MAX_PX, x));
}

export function swipeRow(node: HTMLElement, actions: SwipeActions) {
	let a = actions;
	let x = 0;
	let idle: ReturnType<typeof setTimeout> | undefined;
	let touch: { x: number; y: number; locked: boolean } | undefined;

	// A row on a shelf that scrolls sideways leaves the gesture to the shelf.
	function inScroller() {
		for (let el = node.parentElement; el; el = el.parentElement)
			if (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX))
				return true;
		return false;
	}

	function draw(v: number) {
		x = v;
		if (!v) {
			delete node.dataset.swipe;
			delete node.dataset.armed;
			node.style.removeProperty('--swipe');
			return;
		}
		node.dataset.swipe = v > 0 ? 'queue' : 'like';
		node.dataset.armed = String(Math.abs(v) >= ARM_PX);
		node.style.setProperty('--swipe', `${v}px`);
	}

	function release() {
		const v = x;
		draw(0);
		if (v >= ARM_PX) a.right?.();
		else if (v <= -ARM_PX) a.left?.();
	}

	function onWheel(e: WheelEvent) {
		if (a.off || Math.abs(e.deltaX) <= 2 * Math.abs(e.deltaY) || inScroller()) return;
		e.preventDefault();
		clearTimeout(idle);
		idle = setTimeout(release, 200); // a touchpad has no release event
		draw(clampSwipe(x - e.deltaX, a));
	}

	function onDown(e: PointerEvent) {
		if (e.pointerType === 'touch' && !a.off && !inScroller())
			touch = { x: e.clientX, y: e.clientY, locked: false };
	}
	function onMove(e: PointerEvent) {
		if (!touch) return;
		const dx = e.clientX - touch.x;
		if (!touch.locked) {
			if (Math.abs(dx) < 12 || Math.abs(dx) <= 2 * Math.abs(e.clientY - touch.y)) return;
			touch.locked = true;
			node.setPointerCapture(e.pointerId);
		}
		draw(clampSwipe(dx, a));
	}
	const swallow = (e: Event) => {
		e.stopPropagation();
		e.preventDefault();
	};
	function onUp() {
		if (touch?.locked) {
			// The click that ends a swipe must not also play the row.
			node.addEventListener('click', swallow, { capture: true, once: true });
			setTimeout(() => node.removeEventListener('click', swallow, true), 0);
			release();
		}
		touch = undefined;
	}
	function onCancel() {
		touch = undefined;
		draw(0);
	}

	node.style.touchAction = 'pan-y';
	node.addEventListener('wheel', onWheel, { passive: false });
	node.addEventListener('pointerdown', onDown);
	node.addEventListener('pointermove', onMove);
	node.addEventListener('pointerup', onUp);
	node.addEventListener('pointercancel', onCancel);
	return {
		update(next: SwipeActions) {
			a = next;
		},
		destroy() {
			clearTimeout(idle);
			node.removeEventListener('wheel', onWheel);
			node.removeEventListener('pointerdown', onDown);
			node.removeEventListener('pointermove', onMove);
			node.removeEventListener('pointerup', onUp);
			node.removeEventListener('pointercancel', onCancel);
		}
	};
}
