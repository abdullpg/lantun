// The meters' drawing, on canvas: elements that change a dozen times a second made WebKitGTK
// redraw the page around them (most of a core), a canvas is one small picture.
export type Paint = { muted: string; ink: string; accent: string; clip: string; font: string };

/** The theme's colours, read off an element that carries them as border, text, outline and caret. */
export function paintOf(el: HTMLElement): Paint {
	const css = getComputedStyle(el);
	return { muted: css.borderTopColor, ink: css.color, accent: css.outlineColor, clip: css.caretColor, font: css.fontFamily };
}

/** Sizes the canvas to its box and clears it; CSS pixels from then on. `null` when not shown. */
export function prepare(canvas: HTMLCanvasElement | undefined) {
	const ctx = canvas?.getContext('2d');
	if (!canvas || !ctx || !canvas.clientWidth) return null;
	const px = window.devicePixelRatio || 1;
	const w = canvas.clientWidth;
	const h = canvas.clientHeight;
	if (canvas.width !== Math.round(w * px) || canvas.height !== Math.round(h * px)) {
		canvas.width = Math.round(w * px);
		canvas.height = Math.round(h * px);
	}
	ctx.setTransform(px, 0, 0, px, 0, 0);
	ctx.clearRect(0, 0, w, h);
	return { ctx, w, h };
}

/** A number that runs to its next value instead of jumping there. */
export class Glide {
	private value: number | null = null;
	private last = 0;
	/** The value to show now, on the way to `to`. Silence (at or under `floor`) is taken at once. */
	to(to: number, floor: number, at: number) {
		const step = 1 - Math.exp(-Math.max(0, at - this.last) / 110);
		this.last = at;
		this.value = this.value === null || to <= floor || this.value <= floor ? to : this.value + (to - this.value) * step;
		return this.value;
	}
}
