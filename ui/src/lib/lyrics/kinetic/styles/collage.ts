import { Spring, stressed } from '../core.ts';
import { OUT, make, step, stroke, type Room, type Scene, arrive, leaveAside } from './common.ts';

/** Public-domain plates (Redouté, Audubon), their paper turned white so they sit on ours. */
const PRINTS = ['anemon', 'burung', 'mawar', 'lonceng'];
const CUTS = ['label', 'pen', 'book', 'big', 'type', 'marker'];

/** A scrapbook page: prints pasted around, the cover taped in as a photograph, and the line set
 *  across it in cut-out labels, the pen, the book italic and the display serif. */
export function collage({ host, tl, calm, title }: Room): Scene {
	const board = host.appendChild(make('div', '', 'kx-board'));
	const prints = ['kx-print kx-first', 'kx-print kx-second-print'].map((cls) => {
		const img = board.appendChild(make('div', '', cls)).appendChild(document.createElement('img'));
		img.alt = '';
		return img;
	});
	// A red thread across the sheet, and the song's name written under its print.
	const ns = 'http://www.w3.org/2000/svg';
	const thread = document.createElementNS(ns, 'svg');
	thread.setAttribute('class', 'kx-thread');
	thread.setAttribute('viewBox', '0 0 1600 900');
	thread.setAttribute('preserveAspectRatio', 'none');
	const path = thread.appendChild(document.createElementNS(ns, 'path'));
	path.setAttribute('d', 'M-20 160C220 40 330 250 250 270S140 140 330 110S620 190 760 90M880 830C1080 900 1130 690 1240 720S1190 860 1330 800S1520 640 1640 690');
	path.setAttribute('vector-effect', 'non-scaling-stroke');
	const photo = make('div', '', 'kx-photo');
	photo.append(make('span', title));
	board.append(thread, photo, make('div', '', 'kx-vinyl'));
	const line = board.appendChild(make('p', '', 'kx-cuts'));
	const push = new Spring(1, 30, 11);
	const pan = new Spring(0, 30, 11);
	const marked = stressed(tl);
	let spans: HTMLElement[] = [];
	let row = -1;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				// Fresh prints every four lines.
				prints.forEach((img, n) => {
					const src = `/kolase/${PRINTS[(Math.floor(row / 4) + n) % PRINTS.length]}.webp`;
					if (img.getAttribute('src') === src) return;
					img.src = src;
					if (!calm) img.animate([{ opacity: 0, scale: 1.06, filter: 'blur(0.1em)' }, { opacity: 1, scale: 1, filter: 'blur(0)' }], { duration: 420, easing: OUT });
				});
				spans = tl.rows[row].map((x, k) => make('span', x.text, `kx-cut kx-cut-${CUTS[(k + row) % CUTS.length]}`));
				tl.rows[row].forEach((x, k) => marked.has(x) && spans[k].append(stroke(tl.chorus.has(row))));
				spans.forEach((el, k) => {
					const lasts = tl.rows[row][k].end - tl.rows[row][k].start;
					el.style.transitionDuration = `${calm ? 0 : Math.max(90, Math.min(360, lasts * 0.8))}ms`;
				});
				leaveAside(line, calm);
				line.style.fontSize = '';
				line.replaceChildren(...spans.flatMap((el) => [el, ' ']));
				for (const el of spans) {
					const over = el.offsetWidth / (line.clientWidth * 0.86);
					if (over <= 1) continue;
					el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) / over}px`;
					el.style.setProperty('--kx-tip', '0deg');
				}
				const over = line.offsetHeight / (host.clientHeight * 0.7);
				if (over > 1) line.style.fontSize = `${parseFloat(getComputedStyle(line).fontSize) / Math.sqrt(over)}px`;
				// The camera moves across the desk to each new line, never jumping there.
				push.aim(row % 2 ? 1.06 : 1);
				pan.aim(((row % 3) - 1) * 1.6);
				arrive(line, calm);
			}
			spans.forEach((el, k) => el.classList.toggle('kx-hit', i >= 0 && k <= w.n));
			return i >= 0 ? spans[w.n] : undefined;
		},
		frame(dt) {
			board.style.transform = `translateX(${step(pan, dt, calm)}%) scale(${step(push, dt, calm)})`;
		}
	};
}
