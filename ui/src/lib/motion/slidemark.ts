import { dragPill } from './dragtabs';

// One marker that slides to whichever item of a group is active, instead of each item switching
// its own background on and off. `use:slideMark` on the group; the active item is whatever matches
// `item` (default: data-active, aria-pressed/selected, data-state=active, data-nav-active). The
// marker is a single absolutely placed <span class="slide-mark"> behind the items, measured only
// when the active item changes or the group is resized, never per frame, and moved with `translate`
// (layout.css has its transition, which the motion setting turns off). The active item must not
// paint its own background, or it covers the marker. Colour and radius: `--mark-bg`,
// `--mark-shadow`, and the radius of the active item.
// A pick glides there, its width and height morphing on the way (one absolutely placed box, so
// nothing else lays out); a resize or a scroll moves it at once.
const ACTIVE =
	'[data-active],[aria-pressed="true"],[aria-selected="true"],[data-state="active"],[data-nav-active],[aria-current="page"]';

// `underline`: a bar of that thickness (px) under the active item instead of a pill behind it.
// `pull: false`: for a group whose pick also swaps a heavy page under it (the feed's mood chips);
// its items get no hover lift either (layout.css reads `data-marks`).
export function slideMark(node: HTMLElement, options: { item?: string; underline?: number; pull?: boolean } = {}) {
	const selector = options.item ?? ACTIVE;
	const mark = document.createElement('span');
	mark.className = 'slide-mark';
	mark.setAttribute('aria-hidden', 'true');
	node.prepend(mark);
	if (getComputedStyle(node).position === 'static') node.style.position = 'relative';
	node.style.isolation = 'isolate';
	node.dataset.marks = options.pull === false ? 'still' : '';
	const undrag = dragPill(node, mark, selector);

	let frame = 0;
	let lastEl: Element | undefined;
	let at = '';
	let box = { x: 0, y: 0, w: 0, h: 0 };
	let pull: Animation | undefined;
	// A jump past a neighbour is pulled there: the pill stretches from where it was to where it is
	// going, then lets go of the start. Takes the glide's own duration, so the motion setting holds.
	const stretch = (from: typeof box, to: typeof box) => {
		const gapX = Math.abs(to.x - from.x) - Math.max(from.w, to.w);
		const gapY = Math.abs(to.y - from.y) - Math.max(from.h, to.h);
		const ms = parseFloat(getComputedStyle(mark).transitionDuration) * 1000;
		if (Math.max(gapX, gapY) <= 8 || !(ms > 50)) return;
		const x = Math.min(from.x, to.x);
		const y = Math.min(from.y, to.y);
		const span = {
			x,
			y,
			w: Math.max(from.x + from.w, to.x + to.w) - x,
			h: Math.max(from.y + from.h, to.y + to.h) - y
		};
		const frame = (b: typeof box) => ({ translate: `${b.x}px ${b.y}px`, width: `${b.w}px`, height: `${b.h}px` });
		pull = mark.animate([frame(from), { ...frame(span), offset: 0.4 }, frame(to)], {
			duration: ms,
			easing: 'cubic-bezier(0.3, 0.7, 0.2, 1)'
		});
	};
	const place = () => {
		frame = 0;
		const el = [...node.querySelectorAll<HTMLElement>(selector)].find((e) => e !== mark);
		if (!el || el.offsetParent === null) {
			mark.style.opacity = '0';
			lastEl = undefined;
			return;
		}
		// Offsets, not getBoundingClientRect: a panel that is still opening is scaled, and a box measured
		// then left the marker the wrong size with nothing to measure it again.
		let l = 0;
		let top = 0;
		for (let e: HTMLElement | null = el; e && e !== node; e = e.offsetParent as HTMLElement | null) {
			l += e.offsetLeft;
			top += e.offsetTop;
		}
		const u = options.underline;
		const w = el.offsetWidth;
		const h = u ?? el.offsetHeight;
		const y = u ? top + el.offsetHeight + 3 - u : top;
		// Measured again with nothing changed: leave a glide in flight alone.
		const next = `${l} ${y} ${w} ${h}`;
		const dropped = 'drop' in mark.dataset;
		delete mark.dataset.drop;
		if (el === lastEl && next === at && !dropped) return;
		const glides = dropped || (lastEl !== undefined && el !== lastEl);
		lastEl = el;
		at = next;
		pull?.cancel();
		pull = undefined;
		const to = { x: l, y, w, h };
		// A released drag is already at the finger: it settles, it is not pulled from the old pick.
		if (glides && !dropped) stretch(box, to);
		box = to;
		if (!glides) mark.style.transition = 'none';
		else mark.style.transition = '';
		mark.style.scale = '1';
		mark.style.width = `${w}px`;
		mark.style.height = `${h}px`;
		mark.style.translate = `${l}px ${y}px`;
		mark.style.borderRadius = u ? '0' : getComputedStyle(el).borderRadius;
		mark.style.opacity = '1';
		if (!glides) {
			void mark.offsetWidth; // flush, then give the transition back
			mark.style.transition = '';
		}
	};
	const later = () => {
		if (!frame) frame = requestAnimationFrame(place);
	};

	// Which way the pick went, for the content's slide (layout.css). No layout read here: this runs
	// right after the click's DOM update.
	const current = () => [...node.querySelectorAll(selector)].find((e) => e !== mark);
	let last = current();
	const observed = new Set<Element>();
	const ro = new ResizeObserver(later);
	const watch = () => {
		for (const el of observed) {
			if (!el.isConnected || !node.contains(el)) {
				ro.unobserve(el);
				observed.delete(el);
			}
		}
		for (const el of node.querySelectorAll('button, a[href], [role="tab"]')) {
			if (!observed.has(el)) {
				observed.add(el);
				ro.observe(el);
			}
		}
	};
	const mo = new MutationObserver(() => {
		const el = current();
		if (el && last && el !== last && last.isConnected) {
			const forward = !!(last.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING);
			document.documentElement.dataset.tabDir = node.classList.contains('flex-col')
				? forward
					? 'down'
					: 'up'
				: forward
					? 'right'
					: 'left';
		}
		last = el ?? last;
		watch();
		later();
	});
	mo.observe(node, {
		subtree: true,
		childList: true,
		attributes: true,
		attributeFilter: ['data-active', 'aria-pressed', 'aria-selected', 'data-state', 'data-nav-active', 'aria-current']
	});
	// The items too, not just the group: a theme or a late font can change a chip's width and push
	// the picked one along while the group stays the same size, leaving the marker behind.
	ro.observe(node);
	watch();
	later();

	return {
		destroy() {
			undrag();
			mo.disconnect();
			ro.disconnect();
			observed.clear();
			pull?.cancel();
			pull = undefined;
			if (frame) cancelAnimationFrame(frame);
			mark.remove();
		}
	};
}