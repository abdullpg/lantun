// Sliding an iOS switch with the pointer: the knob follows between its two stops and the side it is
// let go on wins. A plain click still toggles as before.

const INSET = 2; // the knob's gap from each end, as layout.css places it

export function dragSwitch(root: HTMLElement): () => void {
	let id: number | null = null;
	let startX = 0;
	let from = 0;
	let x = 0;
	let max = 0;
	let dragged = false;
	const knob = () => root.querySelector<HTMLElement>('[data-slot="switch-thumb"]');
	const on = () => root.dataset.state === 'checked';

	const down = (e: PointerEvent) => {
		dragged = false;
		if (e.button !== 0 || root.hasAttribute('data-disabled')) return;
		if (getComputedStyle(root).direction !== 'ltr') return;
		id = e.pointerId;
		startX = e.clientX;
		// Captured, so the release still clicks this switch wherever the pointer ended up.
		root.setPointerCapture(e.pointerId);
	};
	const move = (e: PointerEvent) => {
		const el = knob();
		if (e.pointerId !== id || !el) return;
		const dx = e.clientX - startX;
		if (!dragged && Math.abs(dx) < 3) return;
		if (!dragged) {
			dragged = true;
			max = root.clientWidth - el.offsetWidth - INSET;
			from = on() ? max : INSET;
			el.style.transition = 'none';
		}
		x = Math.min(max, Math.max(INSET, from + dx));
		el.style.transform = `translateX(${x}px)`;
	};
	const release = () => {
		id = null;
		const el = knob();
		if (el) el.style.transition = el.style.transform = '';
	};
	const up = (e: PointerEvent) => e.pointerId === id && release();
	// A drag that ends on the side it started from changes nothing.
	const click = (e: MouseEvent) => {
		if (!dragged || !e.detail) return;
		dragged = false;
		if (x > (INSET + max) / 2 !== on()) return;
		e.preventDefault();
		e.stopImmediatePropagation();
	};

	root.addEventListener('pointerdown', down);
	root.addEventListener('pointermove', move);
	root.addEventListener('pointerup', up);
	root.addEventListener('pointercancel', up);
	root.addEventListener('click', click, true);
	return () => {
		release();
		root.removeEventListener('pointerdown', down);
		root.removeEventListener('pointermove', move);
		root.removeEventListener('pointerup', up);
		root.removeEventListener('pointercancel', up);
		root.removeEventListener('click', click, true);
	};
}
