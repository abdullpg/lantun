// The stage folding and unfolding. The layout jumps to its final size at once, then only transform,
// clip-path and opacity play back the difference, so the page never reflows per frame.
export type StageBox = { panel: DOMRect; cover?: DOMRect; size?: string };

const q = <T extends Element>(s: string) => document.querySelector<T>(s);
const coverEl = () => q<HTMLElement>('[data-stage-cover]');

export function measureStage(): StageBox | null {
	const panel = q<HTMLElement>('[data-stage]');
	if (!panel) return null;
	return { panel: panel.getBoundingClientRect(), cover: coverEl()?.getBoundingClientRect(), size: panel.dataset.stage };
}

export function animateStage(from: StageBox | null, ms: number) {
	const panel = q<HTMLElement>('[data-stage]');
	if (!from || !panel || !ms || from.size === panel.dataset.stage) return;
	const to = panel.getBoundingClientRect();
	const timing: KeyframeAnimationOptions = { duration: ms, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' };
	const radius = getComputedStyle(panel).borderTopLeftRadius;
	const delta = from.panel.width - to.width;

	// The page's left edge travels with the panel's right edge.
	q<HTMLElement>('[data-app-main]')?.animate([{ transform: `translateX(${delta}px)` }, { transform: 'none' }], timing);

	// The cover is the same object on both sides: it moves and scales between its two places.
	const cover = coverEl();
	if (cover && from.cover) {
		const c = cover.getBoundingClientRect();
		// Centre to centre, about the default origin: a paused cover also carries its own `scale`, and
		// moving the origin for the animation made it hop when the animation let go.
		const dx = from.cover.x + from.cover.width / 2 - (c.x + c.width / 2);
		const dy = from.cover.y + from.cover.height / 2 - (c.y + c.height / 2);
		cover.animate(
			[
				{ translate: `${dx}px ${dy}px`, transform: `scale(${from.cover.width / c.width})` },
				{ translate: '0 0', transform: 'none' }
			],
			timing
		);
	}

	// The rest arrives one row after another once the edge is mostly there.
	let row = 0;
	for (const el of panel.children)
		if (!el.matches('[data-stage-cover]') && !el.querySelector('[data-stage-cover]'))
			el.animate(
				// No end state: each row lands on its own styles (the hide button is invisible at rest).
				[{ opacity: 0, translate: '0 14px' }, {}],
				{ duration: ms * 0.7, delay: ms * 0.25 + row++ * 40, easing: timing.easing, fill: 'backwards' }
			);
	// The record slides out from behind the cover, turning as it comes.
	panel.querySelector('.stage-vinyl')?.animate(
		// Out if the song is playing, tucked in if paused: the record's own style says which.
		[{ opacity: 0, translate: '-3.5rem 0', rotate: '-120deg' }, {}],
		{ duration: ms * 1.2, delay: ms * 0.3, easing: timing.easing, fill: 'backwards' }
	);

	if (delta < 0) {
		panel.animate([{ clipPath: `inset(0 ${-delta}px 0 0 round ${radius})` }, { clipPath: `inset(0 0 0 0 round ${radius})` }], timing);
	} else {
		// Folding: the wide panel is already gone, so an empty sheet of glass shrinks in its place.
		const ghost = document.createElement('div');
		ghost.className = 'glass pointer-events-none fixed -z-10';
		Object.assign(ghost.style, { left: `${to.x}px`, top: `${to.y}px`, width: `${from.panel.width}px`, height: `${to.height}px`, borderRadius: radius });
		document.body.append(ghost);
		const run = ghost.animate(
			[{ clipPath: `inset(0 0 0 0 round ${radius})`, opacity: 1 }, { clipPath: `inset(0 ${delta}px 0 0 round ${radius})`, opacity: 0 }],
			timing
		);
		run.onfinish = run.oncancel = () => ghost.remove();
	}
}
