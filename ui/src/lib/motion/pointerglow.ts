// A faint light that follows the pointer over glass panels and cards. One element is moved into
// whichever surface is under the pointer, so no surface carries styles of its own and nothing at all
// runs while the pointer is still. Its look is `.pointer-glow` (routes/styles/gestures.css).
const SURFACES = '.glass, [data-settings-card], [data-card-art]';

export function installPointerGlow(): () => void {
	const glow = document.createElement('span');
	glow.className = 'pointer-glow';
	glow.setAttribute('aria-hidden', 'true');
	let frame = 0;
	let at: PointerEvent;
	const paint = () => {
		frame = 0;
		const surface =
			document.documentElement.dataset.motion === 'off'
				? null
				: (at.target as Element | null)?.closest?.<HTMLElement>(SURFACES);
		if (!surface) return glow.remove();
		if (glow.parentElement !== surface) {
			if (getComputedStyle(surface).position === 'static') surface.style.position = 'relative';
			// First, not last: a card that rules between its rows would draw a line under its old last one.
			surface.prepend(glow);
		}
		const box = surface.getBoundingClientRect();
		// A surface drawn scaled (a card lifted on hover) still gets the light under the pointer.
		const scale = box.width / surface.offsetWidth || 1;
		glow.style.setProperty('--x', `${(at.clientX - box.left) / scale}px`);
		glow.style.setProperty('--y', `${(at.clientY - box.top) / scale}px`);
	};
	const onMove = (e: PointerEvent) => {
		if (e.pointerType !== 'mouse') return;
		at = e;
		frame ||= requestAnimationFrame(paint);
	};
	const off = () => glow.remove();
	document.addEventListener('pointermove', onMove, { passive: true });
	document.documentElement.addEventListener('pointerleave', off);
	return () => {
		cancelAnimationFrame(frame);
		glow.remove();
		document.removeEventListener('pointermove', onMove);
		document.documentElement.removeEventListener('pointerleave', off);
	};
}
