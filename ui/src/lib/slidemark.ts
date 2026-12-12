// One marker that slides to whichever item of a group is active, instead of each item switching
// its own background on and off. `use:slideMark` on the group; the active item is whatever matches
// `item` (default: data-active, aria-pressed/selected, data-state=active, data-nav-active). The
// marker is a single absolutely placed <span class="slide-mark"> behind the items, measured only
// when the active item changes or the group is resized, never per frame, and moved with `translate`
// (layout.css has its transition, which the motion setting turns off). The active item must not
// paint its own background, or it covers the marker. Colour and radius: `--mark-bg`,
// `--mark-shadow`, and the radius of the active item.
// Size changes are scaled, not transitioned: the radius stretches for a few frames, and nothing
// lays out.
const ACTIVE =
	'[data-active],[aria-pressed="true"],[aria-selected="true"],[data-state="active"],[data-nav-active]';

// `underline`: a bar of that thickness (px) under the active item instead of a pill behind it.
export function slideMark(node: HTMLElement, options: { item?: string; underline?: number } = {}) {
	const selector = options.item ?? ACTIVE;
	const mark = document.createElement('span');
	mark.className = 'slide-mark';
	mark.setAttribute('aria-hidden', 'true');
	node.prepend(mark);
	if (getComputedStyle(node).position === 'static') node.style.position = 'relative';
	node.style.isolation = 'isolate';

	let placed = false;
	let frame = 0;
	const place = () => {
		frame = 0;
		const el = [...node.querySelectorAll<HTMLElement>(selector)].find((e) => e !== mark);
		if (!el || el.offsetParent === null) {
			mark.style.opacity = '0';
			return;
		}
		const p = node.getBoundingClientRect();
		const r = el.getBoundingClientRect();
		// The first placement jumps there; only later changes slide.
		if (!placed) mark.style.transition = 'none';
		const u = options.underline;
		const y = (u ? r.bottom + 3 - u : r.top) - p.top - node.clientTop + node.scrollTop;
		const h = u ?? r.height;
		// Resize at once, scaled back to the old size, then let `scale` settle: no layout per frame.
		const oldW = parseFloat(mark.style.width);
		const oldH = parseFloat(mark.style.height);
		if (placed && oldW && oldH && r.width && h) {
			mark.style.transition = 'none';
			mark.style.scale = `${oldW / r.width} ${oldH / h}`;
		}
		mark.style.width = `${r.width}px`;
		mark.style.height = `${h}px`;
		if (placed) {
			void mark.offsetWidth;
			mark.style.transition = '';
		}
		mark.style.scale = '1';
		mark.style.translate = `${r.left - p.left - node.clientLeft + node.scrollLeft}px ${y}px`;
		mark.style.borderRadius = u ? '0' : getComputedStyle(el).borderRadius;
		mark.style.opacity = '1';
		if (!placed) {
			void mark.offsetWidth; // flush, then give the transition back
			mark.style.transition = '';
			placed = true;
		}
	};
	const later = () => {
		if (!frame) frame = requestAnimationFrame(place);
	};

	// Which way the pick went, for the content's slide (layout.css). No layout read here: this runs
	// right after the click's DOM update.
	const current = () => [...node.querySelectorAll(selector)].find((e) => e !== mark);
	let last = current();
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
		later();
	});
	mo.observe(node, {
		subtree: true,
		childList: true,
		attributes: true,
		attributeFilter: ['data-active', 'aria-pressed', 'aria-selected', 'data-state', 'data-nav-active']
	});
	const ro = new ResizeObserver(later);
	ro.observe(node);
	later();

	return {
		destroy() {
			mo.disconnect();
			ro.disconnect();
			if (frame) cancelAnimationFrame(frame);
			mark.remove();
		}
	};
}
