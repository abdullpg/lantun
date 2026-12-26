// Drag a notice sideways to flick it away, with a mouse or a finger. Short of the mark it springs back.
const AWAY_PX = 60;

export function swipeAway(node: HTMLElement, away: () => void) {
	let from: number | undefined;
	let dx = 0;
	const draw = (x: number) => {
		node.style.translate = x ? `${x}px 0` : '';
		node.style.opacity = x ? `${Math.max(0.3, 1 - Math.abs(x) / 240)}` : '';
	};
	const down = (e: PointerEvent) => {
		if (e.button === 0) from = e.clientX;
	};
	const move = (e: PointerEvent) => {
		if (from === undefined || !e.buttons) return;
		const x = e.clientX - from;
		// A few pixels of slack, so a click on the notice stays a click.
		if (!dx && Math.abs(x) < 6) return;
		if (!dx) node.setPointerCapture(e.pointerId);
		draw((dx = x));
	};
	const up = () => {
		from = undefined;
		if (!dx) return;
		// The click that ends a drag must not also press what is under the pointer.
		const swallow = (e: Event) => (e.stopPropagation(), e.preventDefault());
		node.addEventListener('click', swallow, { capture: true, once: true });
		setTimeout(() => node.removeEventListener('click', swallow, true), 0);
		if (Math.abs(dx) < AWAY_PX) {
			draw(0);
		} else {
			node.style.transition = 'translate 180ms ease-in, opacity 180ms ease-in';
			node.style.translate = `${Math.sign(dx) * 120}% 0`;
			node.style.opacity = '0';
			setTimeout(away, 180);
		}
		dx = 0;
	};
	node.style.touchAction = 'pan-y';
	node.addEventListener('pointerdown', down);
	node.addEventListener('pointermove', move);
	node.addEventListener('pointerup', up);
	node.addEventListener('pointercancel', up);
	return {
		destroy() {
			node.removeEventListener('pointerdown', down);
			node.removeEventListener('pointermove', move);
			node.removeEventListener('pointerup', up);
			node.removeEventListener('pointercancel', up);
		}
	};
}
