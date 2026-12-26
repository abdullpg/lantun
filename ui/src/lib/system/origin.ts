// Where a view grows from: the pointer, or the app's mark in the title bar's corner when the
// pointer is nowhere in the window. Kept as a fraction of the window, because theater mode makes
// the window fullscreen between the key press and the first frame.
export type Spot = { x: number; y: number };

let pointer: Spot | null = null;

if (typeof window !== 'undefined') {
	const note = (e: PointerEvent) => (pointer = { x: e.clientX / innerWidth, y: e.clientY / innerHeight });
	addEventListener('pointermove', note, { capture: true, passive: true });
	addEventListener('pointerdown', note, { capture: true, passive: true });
	document.documentElement.addEventListener('pointerleave', () => (pointer = null));
}

export function spot(): Spot {
	if (pointer) return pointer;
	const mark = document.querySelector('[data-app-mark]')?.getBoundingClientRect();
	// Hidden on a narrow window: then the corner it would have been in.
	return mark?.width
		? { x: (mark.x + mark.width / 2) / innerWidth, y: (mark.y + mark.height / 2) / innerHeight }
		: { x: 0.02, y: 0.04 };
}

/** The spot as a `transform-origin` for an element whose box is `box`. */
export const originIn = (at: Spot, box: DOMRect) =>
	`${Math.round(at.x * innerWidth - box.left)}px ${Math.round(at.y * innerHeight - box.top)}px`;
