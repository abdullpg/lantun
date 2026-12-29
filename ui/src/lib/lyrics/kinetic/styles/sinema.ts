// The cover as a film: the whole picture as a still to one side, its own blur filling the frame
// behind, black bars above and below, and the line set in a fine italic beside it. Each section dips
// through black and changes sides.
import { paced, sectionsOf } from '../core.ts';
import { OUT, fit, make, type Room, type Scene, fadeAway, focusIn } from './common.ts';
import { key, lockup } from './posters.ts';

export function sinema({ host, tl, light, calm }: Room): Scene {
	const film = host.appendChild(make('div', '', 'kx-film'));
	const shot = film.appendChild(make('i', '', 'kx-shot'));
	const still = film.appendChild(make('i', '', 'kx-still'));
	film.append(make('i', '', 'kx-sun'), make('i', '', 'kx-bars'));
	const caption = film.appendChild(make('p', '', 'kx-caption'));
	const dip = film.appendChild(make('i', '', 'kx-dip'));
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
					film.dataset.side = part % 2 ? 'right' : 'left';
					if (!calm && !light) {
						dip.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 700, easing: OUT });
						// Found out of focus and over-bright, as a lens finds a new shot.
						film.animate([{ filter: 'blur(14px) brightness(1.35)' }, { filter: 'blur(0) brightness(1)' }], { duration: 900, easing: OUT });
					}
				}
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				spans = texts.map((text) => make('span', text));
				fadeAway(caption, calm || light);
				caption.style.fontSize = '';
				caption.replaceChildren(...spans.flatMap((el) => [el, ' ']));
				const tall = caption.offsetHeight / (host.clientHeight * 0.6);
				if (tall > 1) caption.style.fontSize = `${parseFloat(getComputedStyle(caption).fontSize) / Math.sqrt(tall)}px`;
				if (row % 2 === 0 && texts.length > 2 && texts.length < 12) {
					caption.style.fontSize = '';
					lockup(caption, spans, key(texts, tl.timed ? tl.rows[row] : undefined), caption.clientWidth, host.clientHeight * 0.62);
				}
				fit(caption, host, 0.4);
				focusIn(caption, calm || light);
			}
			spans.forEach((el, k) => {
				const sung = i >= 0 && (!tl.timed || k <= w.n);
				if (sung && !el.classList.contains('kx-hit') && !tl.timed) el.style.transitionDelay = `${k * paced(spans.length, w.end - w.start)}ms`;
				el.classList.toggle('kx-hit', sung);
			});
			return i >= 0 ? spans[tl.timed ? w.n : 0] : undefined;
		},
		frame(dt) {
			age += dt;
			// A slow push in, as on a long take: the still a little, what is behind it more.
			if (calm) return;
			// In and back out: stopped at its furthest, the picture stood dead for the rest of a part.
			still.style.scale = String(1 + 0.045 * (1 - Math.cos(age * 0.22)));
			shot.style.scale = String(1.14 + 0.1 * (1 - Math.cos(age * 0.16)));
		}
	};
}
