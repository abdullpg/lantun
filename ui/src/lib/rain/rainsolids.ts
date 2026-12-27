// What rain can land on, read off the page as it looks: a picture or a filled button is its own
// shape with its own corners, and anything else is the letters it shows, word by word. An invisible
// box holds no water.
import type { Solid } from './rain';

const BOXES = 'img, button, a[href], input[type="range"], [role="slider"], .stage-vinyl, [data-settings-card]';
/** Enough for the fullest page; the rain tests each falling drop against every one. */
const MOST = 700;

const scratch = document.createElement('canvas');
const inks = new Map<string, Solid['ink']>();
/** The shape of a word, read by painting it. */
function inkOf(style: CSSStyleDeclaration, box: DOMRect, text: string, scale: number, big: boolean): Solid['ink'] {
	const w = Math.ceil(box.width);
	const h = Math.ceil(box.height);
	// The kinetic lyrics' words are many times the size of anything else on the page.
	if (w < 2 || h < 2 || w > (big ? 2000 : 900) || h > (big ? 700 : 140)) return undefined;
	// Painted small when large: a drop cannot tell, and a word that is still growing is read often.
	const fine = h > 140 ? 140 / h : 1;
	const font = `${style.fontStyle} ${style.fontWeight} ${(parseFloat(style.fontSize) * scale).toFixed(1)}px ${style.fontFamily}`;
	if (style.textTransform === 'uppercase') text = text.toUpperCase();
	const key = `${font}|${w}x${h}|${text}`;
	let ink = inks.get(key);
	if (ink) return ink;
	if (inks.size > 1500) inks.clear();
	const [pw, ph] = [Math.max(2, Math.ceil(w * fine)), Math.max(2, Math.ceil(h * fine))];
	scratch.width = pw;
	scratch.height = ph;
	const ctx = scratch.getContext('2d', { willReadFrequently: true })!;
	ctx.scale(fine, fine);
	ctx.font = font;
	const m = ctx.measureText(text);
	ctx.fillText(text, 0, (h - m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 2 + m.fontBoundingBoxAscent, w);
	const data = ctx.getImageData(0, 0, pw, ph).data;
	const top = new Int16Array(w).fill(-1);
	const bottom = new Int16Array(w).fill(-1);
	for (let x = 0; x < w; x++) {
		const col = Math.min(pw - 1, Math.floor(x * fine));
		for (let y = 0; y < ph; y++)
			if (data[(y * pw + col) * 4 + 3] > 110) {
				if (top[x] < 0) top[x] = Math.round(y / fine);
				bottom[x] = Math.round(y / fine);
			}
	}
	inks.set(key, (ink = { top, bottom }));
	return ink;
}

const unseen = (colour: string) => colour === 'transparent' || /[,/]\s*0\)$/.test(colour);
/** Has an edge the eye can see. */
const boxed = (style: CSSStyleDeclaration) =>
	!unseen(style.backgroundColor) ||
	style.backgroundImage !== 'none' ||
	style.boxShadow !== 'none' ||
	(parseFloat(style.borderTopWidth) > 0 && !unseen(style.borderTopColor));

/** The corner the eye sees: its own, or that of a wrapper the same size that clips it. */
function corner(el: Element, box: DOMRect): number {
	let out = 0;
	for (let at: Element | null = el, i = 0; at && i < 3; at = at.parentElement, i++) {
		const r = i ? at.getBoundingClientRect() : box;
		if (Math.abs(r.width - box.width) > 3 || Math.abs(r.height - box.height) > 3) break;
		const radius = getComputedStyle(at).borderTopLeftRadius;
		out = Math.max(out, radius.endsWith('%') ? (parseFloat(radius) / 100) * box.width : parseFloat(radius) || 0);
	}
	return out;
}

/** Sheets of paper: rain lands on the top edge, not on the print. */
const SHEETS = '[data-rain][data-look="halaman"], [data-rain][data-look="tulisan"]';

/** Too faded to hold water: a queued or a passed word, counted through what it lies in. */
function faint(el: Element, top: Element): boolean {
	let seen = 1;
	for (let at: Element | null = el; at && at !== top; at = at.parentElement) seen *= Number(getComputedStyle(at).opacity);
	return seen < 0.4;
}

const ids = new WeakMap<Node, number>();
let nextId = 0;

export function solidsIn(room: HTMLElement, frame: DOMRect): Solid[] {
	const out: Solid[] = [];
	const clips = new Map<Element, DOMRect>();
	/** Scrolled out of its list, or off the view. */
	const hidden = (el: Element, box: DOMRect) => {
		if (box.bottom < frame.top || box.top > frame.bottom || box.right < frame.left || box.left > frame.right) return true;
		const scroller = el.closest('.overflow-y-auto');
		if (!scroller || scroller === el) return false;
		let clip = clips.get(scroller);
		if (!clip) clips.set(scroller, (clip = scroller.getBoundingClientRect()));
		return box.top < clip.top || box.bottom > clip.bottom;
	};
	const shown = (el: Element) => !el.checkVisibility || el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
	const put = (key: unknown, box: DOMRect, round: number, ink?: Solid['ink'], lift?: Solid['lift']) =>
		out.push({ key, x: box.left - frame.left, y: box.top - frame.top, w: box.width, h: box.height, round, ink, lift });

	const whole = new Set<Element>();
	for (const el of room.querySelectorAll<HTMLElement>(BOXES)) {
		if (out.length >= MOST) break;
		const box = el.getBoundingClientRect();
		if (box.width < 8 || box.height < 8 || box.width * box.height > frame.width * frame.height * 0.45) continue;
		if (hidden(el, box) || !shown(el)) continue;
		if (el instanceof HTMLInputElement) {
			// The line the eye sees, not the taller area that catches the pointer. Upright ones are a rail.
			if (box.width > box.height) {
				// The seek line is a running wave (M3SeekWave.svelte): water lies on the wave, not on the
				// straight line under it.
				const wave = el.parentElement?.querySelector<SVGSVGElement & { lift?: (x: number) => number }>('.m3-seek-svg');
				const off = wave ? box.x - wave.getBoundingClientRect().x : 0;
				put(el, new DOMRect(box.x, box.y + box.height / 2 - 2.5, box.width, 5), 2.5, undefined, wave?.lift && ((x) => wave.lift!(x + off)));
			}
			continue;
		}
		if (!(el instanceof HTMLImageElement) && !el.classList.contains('stage-vinyl') && !boxed(getComputedStyle(el))) continue;
		whole.add(el);
		put(el, box, corner(el, box));
	}

	for (const el of room.querySelectorAll<HTMLElement>(SHEETS)) {
		const box = el.getBoundingClientRect();
		if (shown(el)) put(el, new DOMRect(box.x, box.y, box.width, 5), 2.5);
	}

	const styles = new Map<Element, CSSStyleDeclaration | null>();
	const range = document.createRange();
	const walk = document.createTreeWalker(room, NodeFilter.SHOW_TEXT);
	for (let node = walk.nextNode(); node && out.length < MOST; node = walk.nextNode()) {
		const text = node.textContent!;
		if (!/\S/.test(text)) continue;
		const holder = node.parentElement!;
		let style = styles.get(holder);
		if (style === undefined) {
			const tile = holder.closest(BOXES);
			const box = holder.getBoundingClientRect();
			// The kinetic lyrics are hidden from screen readers, not from the weather.
			const weather = holder.closest('[data-rain]');
			// Off screen, hidden, repeated for a halo, or lying on a box that already catches it.
			const skip = (tile && whole.has(tile)) || !box.width || hidden(holder, box) || holder.closest('[aria-hidden="true"]:not([data-rain]), .sr-only, svg') || !shown(holder) || (weather && (weather.matches(SHEETS) || faint(holder, weather)));
			styles.set(holder, (style = skip ? null : getComputedStyle(holder)));
		}
		if (!style) continue;
		// Lyric lines away from the sung one, and kinetic words, are scaled; the box says by how much.
		const big = !!holder.closest('[data-rain]');
		const line = holder.closest<HTMLElement>('[data-line]') ?? (big ? holder : null);
		const scale = line?.offsetWidth ? line.getBoundingClientRect().width / line.offsetWidth : 1;
		const edge = holder.getBoundingClientRect();
		let id = ids.get(node);
		if (id === undefined) ids.set(node, (id = nextId++));
		let n = 0;
		for (const m of text.matchAll(/\S+/g)) {
			range.setStart(node, m.index);
			range.setEnd(node, m.index + m[0].length);
			const box = range.getBoundingClientRect();
			const key = `${id}:${n++}`;
			// Past the edge of a cut-off title there is nothing to land on.
			if (box.width < 4 || box.height < 8 || box.left >= edge.right || hidden(holder, box) || out.length >= MOST) continue;
			const ink = inkOf(style, box, m[0], scale, big);
			if (ink) put(key, box, 0, ink);
		}
	}
	return out;
}
