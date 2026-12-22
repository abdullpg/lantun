// What an icon does once it has been pressed: each kind moves the way its action goes. Added on
// top of the icon's own transform, so a turned icon stays turned.
const MOVES: Record<string, Keyframe[]> = {
	next: [{ translate: '0' }, { translate: '35% 0', opacity: 0.3 }, { translate: '-20% 0', opacity: 0.3, offset: 0.45 }, { translate: '0' }],
	prev: [{ translate: '0' }, { translate: '-35% 0', opacity: 0.3 }, { translate: '20% 0', opacity: 0.3, offset: 0.45 }, { translate: '0' }],
	spin: [{ rotate: '0deg' }, { rotate: '360deg' }],
	flip: [{ scale: '1 1' }, { scale: '1 -1' }, { scale: '1 1' }],
	turn: [{ rotate: '0deg' }, { rotate: '90deg' }],
	drop: [{ translate: '0' }, { translate: '0 35%' }, { translate: '0' }],
	grow: [{ scale: '1' }, { scale: '1.3' }, { scale: '1' }],
	shrink: [{ scale: '1' }, { scale: '0.7' }, { scale: '1' }]
};

export function installPressFx(): () => void {
	const onClick = (e: Event) => {
		if (document.documentElement.dataset.motion === 'off') return;
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		const button = (e.target as Element | null)?.closest?.('button, [role="button"], summary, a');
		// A button that is only an icon sends a ring out from under the finger.
		if (button && !button.textContent?.trim() && button.querySelector('svg'))
			button.animate(
				[
					{ boxShadow: '0 0 0 0 color-mix(in oklab, currentColor 45%, transparent)' },
					{ boxShadow: '0 0 0 12px transparent' }
				],
				{ duration: 450, easing: 'cubic-bezier(0.2, 0, 0, 1)' }
			);
		for (const icon of button?.querySelectorAll<SVGElement>('svg[class*="ico-"]') ?? []) {
			const kind = /\bico-(\w+)/.exec(icon.getAttribute('class') ?? '')?.[1];
			if (kind && MOVES[kind])
				icon.animate(MOVES[kind], {
					duration: 420,
					easing: 'cubic-bezier(0.34, 1.4, 0.64, 1)',
					composite: 'add'
				});
		}
	};
	// Capture: a button that stops the click from bubbling still animates.
	document.addEventListener('click', onClick, true);
	return () => document.removeEventListener('click', onClick, true);
}