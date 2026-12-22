// Dragging the picked pill of a segmented control, sidebar or tab bar, as on iOS: the pill follows
// the pointer, gives like rubber past either end without leaving the track, and the pick is made on
// release. slidemark.ts installs it on every group it marks.

/** How far past an end the pill can ever get, in px. */
const GIVE = 3;
const rubber = (x: number) => (1 - 1 / ((x * 0.55) / GIVE + 1)) * GIVE;
/** Held to `lo..hi`. An axis with nowhere to go stays put (a single row does not move up or down). */
const travel = (d: number, lo: number, hi: number) =>
	hi - lo < 1 ? 0 : d < lo ? lo - rubber(lo - d) : d > hi ? hi + rubber(d - hi) : d;

export function dragPill(node: HTMLElement, mark: HTMLElement, active: string): () => void {
	const items = () =>
		[...node.querySelectorAll<HTMLElement>('button, a[href], [role="tab"]')].filter(
			(el) => el.offsetParent !== null && !el.hasAttribute('disabled')
		);
	let id: number | null = null;
	let start = { x: 0, y: 0 };
	let base = { x: 0, y: 0 };
	let box = { left: 0, right: 0, top: 0, bottom: 0 };
	let home = box;
	let over: HTMLElement | undefined;
	let dragged = false;

	const down = (e: PointerEvent) => {
		dragged = false;
		const all = items();
		const at = all.find((el) => el.contains(e.target as Node));
		// A group inside a group (the stage's tabs): only the one whose pill is on screen drags.
		if (e.button !== 0 || !at?.matches(active) || !mark.offsetWidth) return;
		// From the first item to the last, and only as far as the group shows (a sidebar scrolls).
		const rects = all.map((el) => el.getBoundingClientRect());
		const view = node.getBoundingClientRect();
		box = {
			left: Math.max(view.left, Math.min(...rects.map((r) => r.left))),
			right: Math.min(view.right, Math.max(...rects.map((r) => r.right))),
			top: Math.max(view.top, Math.min(...rects.map((r) => r.top))),
			bottom: Math.min(view.bottom, Math.max(...rects.map((r) => r.bottom)))
		};
		home = at.getBoundingClientRect();
		const [x = 0, y = 0] = mark.style.translate.split(' ').map(parseFloat);
		base = { x, y };
		start = { x: e.clientX, y: e.clientY };
		id = e.pointerId;
		window.addEventListener('pointermove', move);
		window.addEventListener('pointerup', up);
		window.addEventListener('pointercancel', cancel);
	};
	const move = (e: PointerEvent) => {
		if (e.pointerId !== id) return;
		const dx = e.clientX - start.x;
		const dy = e.clientY - start.y;
		if (!dragged && Math.hypot(dx, dy) < 4) return;
		dragged = true;
		node.dataset.tabdrag = '';
		mark.style.transition = 'none';
		const x = travel(dx, box.left - home.left, box.right - home.right);
		const y = travel(dy, box.top - home.top, box.bottom - home.bottom);
		mark.style.translate = `${base.x + x}px ${base.y + y}px`;
		// The item nearest the pointer, so a gap or a group heading never drops the pick.
		const px = Math.min(Math.max(e.clientX, box.left + 1), box.right - 1);
		const py = Math.min(Math.max(e.clientY, box.top + 1), box.bottom - 1);
		let best = Infinity;
		for (const el of items()) {
			const r = el.getBoundingClientRect();
			const far = Math.hypot(
				Math.max(r.left - px, 0, px - r.right),
				Math.max(r.top - py, 0, py - r.bottom)
			);
			if (far < best) ((best = far), (over = el));
		}
		for (const el of items()) el.toggleAttribute('data-dragover', el === over);
	};
	const finish = (commit: boolean) => {
		window.removeEventListener('pointermove', move);
		window.removeEventListener('pointerup', up);
		window.removeEventListener('pointercancel', cancel);
		id = null;
		delete node.dataset.tabdrag;
		for (const el of items()) el.removeAttribute('data-dragover');
		if (!dragged) return;
		// From where it was let go it slides, once, to wherever it belongs: no second animation on
		// top of the first, so it never travels beyond the track.
		void mark.offsetWidth;
		mark.style.transition = '';
		if (commit && over && !over.matches(active)) {
			mark.dataset.drop = '';
			over.click();
		} else {
			mark.style.translate = `${base.x}px ${base.y}px`;
		}
		over = undefined;
	};
	const up = () => finish(true);
	const cancel = () => finish(false);
	// The click that ends a drag is not a click. Picks made here are `isTrusted: false`, and one from
	// the keyboard has no `detail` (a drag released off the bar leaves `dragged` set).
	const click = (e: MouseEvent) => {
		if (!dragged || !e.isTrusted || !e.detail) return;
		dragged = false;
		e.preventDefault();
		e.stopPropagation();
	};

	node.addEventListener('pointerdown', down);
	node.addEventListener('click', click, true);
	return () => {
		finish(false);
		node.removeEventListener('pointerdown', down);
		node.removeEventListener('click', click, true);
	};
}
