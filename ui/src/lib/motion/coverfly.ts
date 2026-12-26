// The cover flies from the card or row that was clicked into the stage's sleeve when that click
// changes the song. A picture-only ghost: it takes no clicks and is gone when it lands.
import { motionMs } from '$lib/theme/theme.svelte';

/** A click older than this did not start the song that is starting now. */
const FRESH_MS = 4000;
let press: { src: string; rect: DOMRect; at: number } | undefined;

function onClick(e: Event) {
	press = undefined; // any other click (Next, say) means the old one started nothing
	const target = e.target as Element;
	const item = target.closest('[data-card], [role="button"][data-ctx]');
	if (!item) return;
	// Like, ⋯ and the artist link act on the item without playing it.
	const control = target.closest('button, a');
	if (control && item.contains(control) && !control.matches('[data-card-play]')) return;
	const img = item.querySelector('img');
	const rect = img?.getBoundingClientRect();
	if (img?.currentSrc && rect?.width) press = { src: img.currentSrc, rect, at: performance.now() };
}

export function watchCoverPress(): () => void {
	document.addEventListener('click', onClick, true);
	return () => document.removeEventListener('click', onClick, true);
}

export function flyCover() {
	const from = press;
	press = undefined;
	const ms = motionMs(520);
	if (!from || !ms || performance.now() - from.at > FRESH_MS) return;
	const cover = document.querySelector('[data-stage-cover]');
	const to = cover?.getBoundingClientRect();
	if (!cover || !to?.width) return;
	const ghost = new Image();
	ghost.src = from.src;
	ghost.alt = '';
	Object.assign(ghost.style, {
		position: 'fixed',
		left: `${to.left}px`,
		top: `${to.top}px`,
		width: `${to.width}px`,
		height: `${to.height}px`,
		objectFit: 'cover',
		borderRadius: getComputedStyle(cover).borderRadius,
		transformOrigin: '0 0',
		pointerEvents: 'none',
		zIndex: '60',
		boxShadow: '0 20px 44px rgb(0 0 0 / 0.4)'
	});
	document.body.append(ghost);
	ghost
		.animate(
			[
				{
					translate: `${from.rect.left - to.left}px ${from.rect.top - to.top}px`,
					scale: `${from.rect.width / to.width} ${from.rect.height / to.height}`
				},
				{ translate: '0 0', scale: '1 1' }
			],
			// The curve iOS uses for a sheet: quick off the mark, long soft landing.
			{ duration: ms, easing: 'cubic-bezier(0.32, 0.72, 0, 1)' }
		)
		.finished.catch(() => {})
		.finally(() => ghost.remove());
}
