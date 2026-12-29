// Gugus (`../css/gugus.css`): the word being sung large in the middle, the ones just sung small above
// it. Words are swapped where they stand; nothing travels up or down.
import { paced, peak } from '../core.ts';
import { OUT, fit, make, type Room, type Scene } from './common.ts';
import { lockup } from './posters.ts';

const clean = (t: string) => t.replace(/^["“'(]+|[,;:."”')]+$/g, '') || t;

export function gugus({ host, tl, calm }: Room): Scene {
	const box = host.appendChild(make('div', '', 'kx-gugus'));
	let shown = -1;
	let hero: HTMLElement | undefined;
	return {
		show(i) {
			if (i < 0 || i === shown) return hero;
			shown = i;
			const w = tl.words[i];
			const set = make('div', '', 'kx-gugus-set');
			box.replaceChildren(set);
			const ms = Math.max(600, w.end - w.start);
			if (tl.timed) {
				const trail = set.appendChild(make('div', '', 'kx-gugus-trail'));
				for (const p of tl.words.slice(Math.max(0, i - 3), i)) if (p.end > w.start - 2000) trail.append(make('i', clean(p.text)));
				hero = set.appendChild(make('b', clean(w.text)));
				fit(hero, host, 0.8);
				if (!calm) hero.animate([{ opacity: 0, scale: 0.86 }, { opacity: 1, scale: 1 }], { duration: 220, easing: OUT });
			} else {
				// A line timed as a whole: its heaviest word large, the rest set round it.
				const texts = w.text.trim().split(/\s+/).map(clean);
				const spans = texts.map((t) => make('span', t));
				lockup(set, spans, peak(texts), host.clientWidth * 0.8, host.clientHeight * 0.7);
				hero = set;
				if (!calm)
					spans.forEach((el, k) =>
						el.animate([{ opacity: 0, scale: 1.12 }, { opacity: 1, scale: 1 }], { duration: 260, delay: k * paced(spans.length, ms), easing: OUT, fill: 'backwards' })
					);
			}
			// Held over a long note, the shot still comes closer.
			if (!calm) set.animate([{ scale: 1 }, { scale: 1.06 }], { duration: Math.max(1400, ms), easing: 'ease-out', fill: 'forwards' });
			return hero;
		},
		frame() {}
	};
}
