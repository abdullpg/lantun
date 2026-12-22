import { dragPill } from './dragtabs';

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
	'[data-active],[aria-pressed="true"],[aria-selected="true"],[data-state="active"],[data-nav-active],[aria-current="page"]';

// `underline`: a bar of that thickness (px) under the active item instead of a pill behind it.
// `pull: false` keeps the plain slide: for a group whose pick also swaps a heavy page under it (the
// feed's mood chips), where an animation sharing the main thread with that swap is what stutters.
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

	let placed = false;
	let frame = 0;
	let lastEl: Element | undefined;
	let prev: { l: number; y: number; w: number; h: number } | null = null;
	let anim: Animation | undefined;
	// The marker is pulled: it stretches towards the new item, leads with its far edge, then the tail
	// catches up and it settles, a little squashed in the middle like a drop of water. Transform only
	// (`translate`/`scale`, origin top left), once per pick, never per frame.
	const pull = (a: NonNullable<typeof prev>, l: number, y: number, w: number, h: number, ms: number) => {
		const horizontal = Math.abs(l - a.l) >= Math.abs(y - a.y);
		const x0 = Math.min(a.l, l);
		const y0 = Math.min(a.y, y);
		const mid = horizontal
			? { x: x0, y: y + h * 0.05, sx: (Math.max(a.l + a.w, l + w) - x0) / w, sy: 0.9 }
			: { x: l + w * 0.05, y: y0, sx: 0.9, sy: (Math.max(a.y + a.h, y + h) - y0) / h };
		anim?.cancel();
		anim = mark.animate(
			[
				{ translate: `${a.l}px ${a.y}px`, scale: `${a.w / w} ${a.h / h}` },
				{ translate: `${mid.x}px ${mid.y}px`, scale: `${mid.sx} ${mid.sy}`, offset: 0.42, easing: 'cubic-bezier(0.2, 0.9, 0.3, 1.1)' },
				{ translate: `${l}px ${y}px`, scale: '1 1' }
			],
			{ duration: ms, easing: 'cubic-bezier(0.45, 0, 0.2, 1)' }
		);
	};
	const place = () => {
		frame = 0;
		const el = [...node.querySelectorAll<HTMLElement>(selector)].find((e) => e !== mark);
		if (!el || el.offsetParent === null) {
			mark.style.opacity = '0';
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
		const r = { width: el.offsetWidth, height: el.offsetHeight };
		const u = options.underline;
		const y = u ? top + r.height + 3 - u : top;
		const h = u ?? r.height;
		// The motion setting lives in the marker's own transition length: 0 when motion is off.
		const ms = parseFloat(getComputedStyle(mark).transitionDuration) * 1000 * 1.25;
		const dropped = 'drop' in mark.dataset && el !== lastEl;
		if (dropped) delete mark.dataset.drop;
		const picked = !dropped && options.pull !== false && placed && lastEl && el !== lastEl && prev && ms > 0 && r.width && h;
		lastEl = el;
		if (picked) {
			// Final state first (what the animation lands on), then the pull plays over it.
			mark.style.transition = 'none';
			mark.style.width = `${r.width}px`;
			mark.style.height = `${h}px`;
			mark.style.scale = '1';
			mark.style.translate = `${l}px ${y}px`;
			void mark.offsetWidth; // settle the final state, then give the transition back
			mark.style.transition = '';
			pull(prev!, l, y, r.width, h, ms);
		} else {
			// First placement, a resize or a scroll: no pull. A resize is scaled, not laid out.
			if (!placed) mark.style.transition = 'none';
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
			mark.style.translate = `${l}px ${y}px`;
		}
		prev = { l, y, w: r.width, h };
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
		attributeFilter: ['data-active', 'aria-pressed', 'aria-selected', 'data-state', 'data-nav-active', 'aria-current']
	});
	const ro = new ResizeObserver(later);
	ro.observe(node);
	later();

	return {
		destroy() {
			undrag();
			mo.disconnect();
			ro.disconnect();
			if (frame) cancelAnimationFrame(frame);
			anim?.cancel();
			mark.remove();
		}
	};
}
