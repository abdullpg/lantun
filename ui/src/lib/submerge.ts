// What the water has reached floats: covers, cards, buttons and lines of text ride the waves, tilt
// with their slope and drift in the current. Only the CSS `translate` and `rotate` properties are
// written, so nothing loses its place or stops taking clicks, and both are taken off again when the
// water leaves.
import { bob, ride, type Float } from './flood.ts';

/** Moved as one piece, whatever is inside: a card whose cover, title and buttons float apart is a
 *  broken card, and a box that clips would cut what floats inside it. */
const WHOLE =
	'img, button, a[href], [data-card], [data-pick], [data-settings-card], [data-line], .m3-seek, .overflow-hidden, .marquee-box, .stage-vinyl';
const LEFT_ALONE = 'canvas, video, svg, input, select, textarea, [role="slider"], [aria-hidden="true"]';
const MOST = 120;
/** What `transition: all` stands for on a button, without the two the water writes. */
const EASED = 'color, background-color, border-color, box-shadow, opacity, scale, transform';
/** The stretch the surface's slope is read over, the same for everything that starts at one x. */
const SPAN = 140;
/** Kept clear of a clipping edge: layout rounds to whole pixels, the edge does not. */
const SPARE = 2;

interface Item {
	el: HTMLElement;
	/** Where it sits when nothing moves it, against the view. */
	x: number;
	y: number;
	w: number;
	h: number;
	heave: Float;
	tilt: Float;
	/** How far it may go each way before a box around it cuts it. */
	gap: Gap;
	/** The move and lean last written. */
	dx: number;
	dy: number;
}
interface Gap {
	l: number;
	r: number;
	t: number;
	b: number;
}
export interface Sunk {
	x: number;
	y: number;
	w: number;
}

/** A transform makes an element the frame its absolute and fixed children are placed against: one
 *  that was not that already would throw them across the view. */
function canMove(el: HTMLElement, style: CSSStyleDeclaration): boolean {
	if (style.display === 'inline' || style.display === 'contents' || style.position === 'fixed' || style.position === 'sticky') return false;
	// Tailwind places things with these two; writing over them would move the thing for good.
	if (style.translate !== 'none' || style.rotate !== 'none') return false;
	const inside = el.querySelectorAll('*');
	if (inside.length > 60) return false;
	for (const child of inside) {
		const at = getComputedStyle(child).position;
		if (at === 'fixed' || (at === 'absolute' && style.position === 'static')) return false;
	}
	return true;
}

/** The room left, at rest, inside every box above `el` that clips. A side already cut gives none. */
function gapOf(el: HTMLElement, box: { l: number; r: number; t: number; b: number }, top: HTMLElement, boxes: Map<Element, DOMRect | null>): Gap {
	const gap = { l: Infinity, r: Infinity, t: Infinity, b: Infinity };
	for (let a = el.parentElement; a && a !== top; a = a.parentElement) {
		let clip = boxes.get(a);
		if (clip === undefined) {
			const s = getComputedStyle(a);
			boxes.set(a, (clip = s.overflowX === 'visible' && s.overflowY === 'visible' ? null : a.getBoundingClientRect()));
		}
		if (!clip) continue;
		gap.l = Math.max(0, Math.min(gap.l, box.l - clip.left - SPARE));
		gap.r = Math.max(0, Math.min(gap.r, clip.right - box.r - SPARE));
		gap.t = Math.max(0, Math.min(gap.t, box.t - clip.top - SPARE));
		gap.b = Math.max(0, Math.min(gap.b, clip.bottom - box.b - SPARE));
	}
	return gap;
}

/** `v` kept within what there is room for, after `spent` of it went to the lean. */
const within = (v: number, before: number, after: number, spent: number) =>
	Math.min(Math.max(0, after - spent), Math.max(-Math.max(0, before - spent), v));

export function submerger(room: HTMLElement) {
	const items = new Map<HTMLElement, Item>();
	let looked = -1e9;
	let clock = 0;
	/** Something on the page may have moved since the last look. */
	let stale = true;
	/** How many float at once; fewer on a machine that is struggling. */
	let most = MOST;

	const rest = (el: HTMLElement) => {
		el.style.translate = '';
		el.style.rotate = '';
	};
	/** Out of the water for good: its own transitions come back. */
	const free = (el: HTMLElement) => {
		rest(el);
		el.style.transitionProperty = '';
	};

	function look(frame: DOMRect) {
		const found = new Set<HTMLElement>();
		const boxes = new Map<Element, DOMRect | null>();
		const walk = document.createTreeWalker(room, NodeFilter.SHOW_ELEMENT, {
			acceptNode(node) {
				const el = node as HTMLElement;
				if (found.size >= most || el.matches(LEFT_ALONE)) return NodeFilter.FILTER_REJECT;
				const says = () => [...el.childNodes].some((n) => n.nodeType === Node.TEXT_NODE && /\S/.test(n.textContent!));
				if (!el.matches(WHOLE) && !says()) return NodeFilter.FILTER_SKIP;
				const box = el.getBoundingClientRect();
				// Off the view, or so big that moving it would move the page.
				if (box.bottom < frame.top || box.top > frame.bottom || box.width < 8 || box.height < 8) return NodeFilter.FILTER_SKIP;
				if (box.height > frame.height * 0.45 || box.width * box.height > frame.width * frame.height * 0.3) return NodeFilter.FILTER_SKIP;
				// A page lying under the player view is still laid out there: what can't be seen must not
				// take up the places of what can. The water's own canvases don't take the pointer.
				const at = (from: number, to: number, most: number) => Math.min(most - 1, Math.max(0, (from + to) / 2));
				const hit = document.elementFromPoint(at(box.left, box.right, innerWidth), at(box.top, box.bottom, innerHeight));
				const had = items.get(el);
				// One under the pointer stays in, whatever is laid over it (a tooltip, its own menu
				// button): dropped from the water it would snap back to rest under the hand.
				const held = had && el.matches(':hover, :focus-within');
				if (!held && hit && !el.contains(hit) && !hit.contains(el)) return NodeFilter.FILTER_SKIP;
				if (!had) {
					const style = getComputedStyle(el);
					if (!canMove(el, style)) return NodeFilter.FILTER_SKIP;
					// One that eases its own moves would chase the water a step behind, restarting a
					// transition every frame.
					if (/(^|, )(all|translate|rotate)(,|$)/.test(style.transitionProperty) && parseFloat(style.transitionDuration) > 0)
						el.style.transitionProperty =
							style.transitionProperty
								.split(', ')
								.map((p) => (p === 'all' ? EASED : p))
								.filter((p) => p !== 'translate' && p !== 'rotate')
								.join(', ') || 'none';
				}
				found.add(el);
				const item = had ?? { el, x: 0, y: 0, w: 0, h: 0, heave: { y: 0, v: 0 }, tilt: { y: 0, v: 0 }, gap: { l: 0, r: 0, t: 0, b: 0 }, dx: 0, dy: 0 };
				// Where it rests: its own size about the middle of the box, less the move it has now.
				const w = el.offsetWidth || box.width;
				const h = el.offsetHeight || box.height;
				const l = box.left + box.width / 2 - w / 2 - item.dx;
				const t = box.top + box.height / 2 - h / 2 - item.dy;
				const gap = gapOf(el, { l, r: l + w, t, b: t + h }, room, boxes);
				Object.assign(item, { x: l - frame.left, y: t - frame.top, w, h, gap });
				items.set(el, item);
				return NodeFilter.FILTER_REJECT;
			}
		});
		while (walk.nextNode());
		for (const [el] of items)
			if (!found.has(el)) {
				free(el);
				items.delete(el);
			}
	}

	return {
		touch() {
			stale = true;
		},
		/** `surface` is the water's y at an x of the view, `still` where it lies when flat. Returns
		 *  what is under, for the bubbles to come off. */
		step(frame: DOMRect, surface: (x: number) => number, still: number, dt: number, fewer = false): Sunk[] {
			clock += dt;
			most = fewer ? MOST / 2 : MOST;
			// Measuring the page is the dear part: soon after it changes, and seldom otherwise.
			if (clock - looked > (stale ? 0.4 : 2.5)) {
				looked = clock;
				stale = false;
				look(frame);
			}
			const under: Sunk[] = [];
			for (const item of items.values()) {
				const { el, x, y, w, h, gap } = item;
				// Read at the left edge: a cover, its title and the artist under it share that, and
				// their middles do not.
				const { sunk, lift, drift, sway } = ride(x, y + h, surface(x), still, clock);
				if (sunk) under.push({ x, y: y + h * 0.3, w });
				// Under the pointer or the keyboard's focus it holds still, so it can be hit.
				if (el.matches(':hover, :focus-within')) continue;
				// A long line leans less, or its ends would swing wildly.
				// Nor further than its ends have room for: rows in a list barely lean at all.
				const tight = Math.min((2 * Math.min(gap.t, gap.b)) / Math.max(w, 1), (2 * Math.min(gap.l, gap.r)) / Math.max(h, 1));
				const most = Math.min(2.8, 480 / Math.max(w, 1), (tight * 180) / Math.PI);
				const slope = (Math.atan2(surface(x + SPAN) - surface(x), SPAN) * 180) / Math.PI;
				const lean = Math.min(most, Math.max(-most, sunk * slope * 2 + sway));
				bob(item.heave, lift, dt);
				bob(item.tilt, lean, dt);
				if (!sunk && Math.abs(item.heave.y) < 0.1 && Math.abs(item.tilt.y) < 0.02) {
					rest(el);
					item.dx = item.dy = 0;
				} else {
					const turn = Math.min(most, Math.max(-most, item.tilt.y));
					// What the lean takes of the room, above and below and at the sides.
					const sin = Math.abs(Math.sin((turn * Math.PI) / 180));
					item.dx = within(drift, gap.l, gap.r, (h * sin) / 2);
					item.dy = within(item.heave.y, gap.t, gap.b, (w * sin) / 2);
					// Half a pixel and a twentieth of a degree are finer than the eye: don't restyle for less.
					// Toward zero, so rounding never spends room that isn't there.
					const translate = `${(Math.trunc(item.dx * 4) / 4).toString()}px ${(Math.trunc(item.dy * 4) / 4).toString()}px`;
					const rotate = `${(Math.trunc(turn * 20) / 20).toString()}deg`;
					if (el.style.translate !== translate) el.style.translate = translate;
					if (el.style.rotate !== rotate) el.style.rotate = rotate;
				}
			}
			return under;
		},
		release() {
			for (const [el] of items) free(el);
			items.clear();
			looked = -1e9;
		}
	};
}
