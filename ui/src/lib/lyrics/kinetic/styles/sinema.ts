// The cover as a shot from a film: it drifts, the sun comes in from one side with a flare across the
// lens, black bars above and below, and the line set small under the picture like a subtitle.
import { sectionsOf } from '../core.ts';
import { OUT, make, type Room, type Scene } from './common.ts';

/** Where each shot leans: the point it closes on, in % of the picture. */
const FRAMES = ['30% 40%', '70% 35%', '50% 65%', '45% 25%'];

export function sinema({ host, tl, light, calm }: Room): Scene {
	const film = host.appendChild(make('div', '', 'kx-film'));
	const shot = film.appendChild(make('i', '', 'kx-shot'));
	film.append(make('i', '', 'kx-sun'), make('i', '', 'kx-flare'), make('i', '', 'kx-orb'), make('i', '', 'kx-bars'));
	const caption = film.appendChild(make('p', '', 'kx-caption'));
	const flash = film.appendChild(make('i', '', 'kx-white'));
	let spans: HTMLElement[] = [];
	let row = -1;
	let part = -1;
	let age = 0;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				const next = sectionsOf(tl)[row];
				if (next !== part) {
					part = next;
					age = 0;
					shot.style.transformOrigin = FRAMES[part % FRAMES.length];
					if (!calm && !light) flash.animate([{ opacity: 0.85 }, { opacity: 0 }], { duration: 900, easing: OUT });
				}
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : [tl.rows[row][0].text];
				spans = texts.map((text) => make('span', text));
				caption.replaceChildren(...spans.flatMap((el) => [el, ' ']));
				if (!calm) caption.animate([{ opacity: 0, translate: '0 1.6cqh' }, { opacity: 1 }], { duration: 380, easing: OUT });
			}
			spans.forEach((el, k) => el.classList.toggle('kx-hit', i >= 0 && (!tl.timed || k <= w.n)));
			return i >= 0 ? spans[tl.timed ? w.n : 0] : undefined;
		},
		frame(dt) {
			age += dt;
			// A slow push in, as on a long take.
			if (!calm) shot.style.transform = `scale(${1.08 + Math.min(0.22, age * 0.014)})`;
		}
	};
}
