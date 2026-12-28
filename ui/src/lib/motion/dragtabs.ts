// Dragging the picked pill of a segmented control, sidebar or tab bar, as on iOS: the pill follows
// the pointer and, on the way from one item to the next, its width and height blend from the one to
// the other; it gives like rubber past either end, and the pick is made on release. slidemark.ts installs it on every group it marks.

/** How far past an end the pill can ever get, in px. */
const GIVE = 3;
const rubber = (x: number, give: number) => (give ? (1 - 1 / ((x * 0.55) / give + 1)) * give : 0);
/** A place the pill can be: its centre and its size, in viewport px. */
type Spot = { x: number; y: number; w: number; h: number };
const blend = (a: Spot, b: Spot, t: number): Spot => ({
	x: a.x + (b.x - a.x) * t,
	y: a.y + (b.y - a.y) * t,
	w: a.w + (b.w - a.w) * t,
	h: a.h + (b.h - a.h) * t
});
/** The spot at `p` along one axis: between two neighbours, as far into their blend as `p` is. */
function along(spots: Spot[], p: number, axis: 'x' | 'y'): Spot {
	let before = spots[0];
	for (const spot of spots) {
		if (p <= spot[axis]) {
			const span = spot[axis] - before[axis];
			return span < 1 ? spot : blend(before, spot, (p - before[axis]) / span);
		}
		before = spot;
	}
	return before;
}
/** Items into rows (one for a segmented control, one each for a sidebar, several for a grid). */
function rowsOf(spots: Spot[]): Spot[][] {
	const rows: Spot[][] = [];
	for (const spot of [...spots].sort((a, b) => a.y - b.y || a.x - b.x)) {
		const row = rows[rows.length - 1];
		if (row && Math.abs(row[0].y - spot.y) < spot.h / 2) row.push(spot);
		else rows.push([spot]);
	}
	for (const row of rows) row.sort((a, b) => a.x - b.x);
	return rows;
}
/** How far the pointer has gone past `lo..hi`, held to the rubber's give. */
const past = (p: number, lo: number, hi: number, give: number) =>
	hi - lo < 1 ? 0 : p < lo ? -rubber(lo - p, give) : p > hi ? rubber(p - hi, give) : 0;
export function dragPill(node: HTMLElement, mark: HTMLElement, active: string): () => void {
	const items = () =>
		[...node.querySelectorAll<HTMLElement>('button, a[href], [role="tab"]')].filter(
			(el) =>
				el.offsetParent !== null &&
				!el.matches(':disabled, [data-nodrag]') &&
				getComputedStyle(el).visibility !== 'hidden'
		);
	let id: number | null = null;
	let start = { x: 0, y: 0 };
	let base = { x: 0, y: 0 };
	// Read once as the drag starts: every item's spot, and the pill's own.
	let rows: Spot[][] = [];
	let home: Spot = { x: 0, y: 0, w: 0, h: 0 };
	let over: HTMLElement | undefined;
	let dragged = false;
	let give = GIVE;
	// Screen px to the group's own px: under a CSS zoom (the island) they are not the same.
	let k = 1;
	// The pill's shape when it was picked up.
	let rest = { w: '', h: '', round: '' };
	const shape = (s: typeof rest) => {
		mark.style.width = s.w;
		mark.style.height = s.h;
		mark.style.borderRadius = s.round;
	};

	// A row wider than its place: swipe it with the pointer, or turn the wheel over it.
	const wide = () => node.scrollWidth > node.clientWidth + 1;
	let swipe: { id: number; x: number; left: number } | null = null;
	const swiping = (e: PointerEvent) => {
		if (e.pointerId !== swipe?.id) return;
		if (!e.buttons) return swiped();
		if (!dragged && Math.abs(e.clientX - swipe.x) < 4) return;
		dragged = true;
		node.dataset.tabdrag = '';
		node.scrollLeft = swipe.left - (e.clientX - swipe.x);
	};
	const swiped = () => {
		window.removeEventListener('pointermove', swiping);
		window.removeEventListener('pointerup', swiped);
		window.removeEventListener('pointercancel', swiped);
		window.removeEventListener('blur', swiped);
		if (swipe) delete node.dataset.tabdrag;
		swipe = null;
	};
	const wheel = (e: WheelEvent) => {
		if (!wide() || Math.abs(e.deltaX) >= Math.abs(e.deltaY)) return;
		const before = node.scrollLeft;
		node.scrollLeft += e.deltaY;
		// At either end the page takes the wheel again.
		if (node.scrollLeft !== before) e.preventDefault();
	};

	const down = (e: PointerEvent) => {
		dragged = false;
		const all = items();
		const at = all.find((el) => el.contains(e.target as Node));
		// A group inside a group (the stage's tabs): only the one whose pill is on screen drags.
		if (e.button !== 0) return;
		if (!at?.matches(active) || !mark.offsetWidth) {
			if (!wide() || e.pointerType !== 'mouse') return;
			swipe = { id: e.pointerId, x: e.clientX, left: node.scrollLeft };
			window.addEventListener('pointermove', swiping);
			window.addEventListener('pointerup', swiped);
			window.addEventListener('pointercancel', swiped);
			window.addEventListener('blur', swiped);
			return;
		}
		const style = getComputedStyle(node);
		// Rubber only where nothing clips: past the end of a scrolling box it would add scroll.
		give = style.overflowX === 'visible' && style.overflowY === 'visible' ? GIVE : 0;
		// Only what the group shows: a sidebar or a row scrolls, and the pill stays out of the hidden part.
		const view = node.getBoundingClientRect();
		const spotOf = (el: Element): Spot => {
			const r = el.getBoundingClientRect();
			return { x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height };
		};
		rows = rowsOf(
			all
				.map(spotOf)
				.filter((s) => s.x > view.left && s.x < view.right && s.y > view.top && s.y < view.bottom)
		);
		if (!rows.length) return;
		home = spotOf(at);
		k = home.w / at.offsetWidth || 1;
		const [x = 0, y = 0] = mark.style.translate.split(' ').map(parseFloat);
		base = { x, y };
		start = { x: e.clientX, y: e.clientY };
		rest = { w: mark.style.width, h: mark.style.height, round: mark.style.borderRadius };
		id = e.pointerId;
		window.addEventListener('pointermove', move);
		window.addEventListener('pointerup', up);
		window.addEventListener('pointercancel', cancel);
		window.addEventListener('blur', cancel);
	};
	const move = (e: PointerEvent) => {
		if (e.pointerId !== id) return;
		if (!e.buttons) return cancel();
		const dx = e.clientX - start.x;
		const dy = e.clientY - start.y;
		if (!dragged && Math.hypot(dx, dy) < 4) return;
		dragged = true;
		node.dataset.tabdrag = '';

		// Where the finger has the pill's middle, and the blend of the items on either side of there.
		const px = home.x + dx;
		const py = home.y + dy;
		const line = rows.map((row) => along(row, px, 'x'));
		const spot = { ...along(line, py, 'y') };
		const flat = rows.flat();
		const xs = flat.map((s) => s.x);
		const ys = flat.map((s) => s.y);
		spot.x += past(px, Math.min(...xs), Math.max(...xs), give);
		spot.y += past(py, Math.min(...ys), Math.max(...ys), give);

		mark.style.transition = 'none';
		mark.style.scale = '1';
		mark.style.width = `${spot.w / k}px`;
		mark.style.height = `${spot.h / k}px`;
		mark.style.translate = `${base.x + (spot.x - spot.w / 2 - (home.x - home.w / 2)) / k}px ${
			base.y + (spot.y - spot.h / 2 - (home.y - home.h / 2)) / k
		}px`;

		// The item the pill is nearest to is the one a release picks.
		let best = Infinity;
		for (const el of items()) {
			const r = el.getBoundingClientRect();
			const far = Math.hypot(r.x + r.width / 2 - spot.x, r.y + r.height / 2 - spot.y);
			if (far < best) ((best = far), (over = el));
		}
		for (const el of items()) el.toggleAttribute('data-dragover', el === over);
		if (over) mark.style.borderRadius = getComputedStyle(over).borderRadius;
	};	const finish = (commit: boolean) => {
		window.removeEventListener('pointermove', move);
		window.removeEventListener('pointerup', up);
		window.removeEventListener('pointercancel', cancel);
		window.removeEventListener('blur', cancel);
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
			shape(rest);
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
	node.addEventListener('wheel', wheel, { passive: false });
	return () => {
		finish(false);
		swiped();
		node.removeEventListener('wheel', wheel);
		node.removeEventListener('pointerdown', down);
		node.removeEventListener('click', click, true);
	};
}
