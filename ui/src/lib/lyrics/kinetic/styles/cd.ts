// A burnt disc on a desk: the cover in its middle, the line being sung written across it in marker,
// and the song's lyrics set in a column beside it. The camera moves between the two.
import { Spring, paced, sectionsOf } from '../core.ts';
import { make, spring, step, type Room, type Scene, fadeAway, focusIn } from './common.ts';

/** How many lines of the song stand in the column at once. */
const SHOWN = 9;

export function cd({ host, tl, calm, title, artist }: Room): Scene {
	const table = host.appendChild(make('div', '', 'kx-table'));
	const disc = table.appendChild(make('div', '', 'kx-cd'));
	disc.append(make('i', '', 'kx-cd-shine'), make('i', '', 'kx-cd-art'), make('b', title, 'kx-cd-name'));
	const hand = disc.appendChild(make('p', '', 'kx-scrawl'));
	const side = table.appendChild(make('div', '', 'kx-sheet'));
	side.append(make('h4', 'Lyrics'));
	const column = side.appendChild(make('div', '', 'kx-lines'));
	const by = side.appendChild(make('div', '', 'kx-by'));
	by.append(make('b', artist), make('span', title));
	const cam = { x: new Spring(0, 40, 10), s: new Spring(1, 34, 9), r: new Spring(0, 30, 9) };
	let spans: HTMLElement[] = [];
	let row = -1;
	const text = (r: number) => tl.rows[r].map((w) => w.text).join(' ');
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				spans = texts.map((t) => make('span', t));
				fadeAway(hand, calm);
				hand.replaceChildren(...spans.flatMap((el) => [el, ' ']));
				hand.style.fontSize = '';
				const over = hand.offsetHeight / (disc.offsetHeight * 0.26);
				if (over > 1) hand.style.fontSize = `${parseFloat(getComputedStyle(hand).fontSize) / Math.sqrt(over)}px`;
				// One long word must not leave the disc either.
				const wide = Math.max(...spans.map((el) => el.offsetWidth)) / hand.clientWidth;
				if (wide > 1) hand.style.fontSize = `${parseFloat(getComputedStyle(hand).fontSize) / wide}px`;
				focusIn(hand, calm);
				const from = Math.max(0, Math.min(row - 4, tl.rows.length - SHOWN));
				column.replaceChildren(
					...tl.rows.slice(from, from + SHOWN).map((_, k) => make('p', text(from + k), from + k === row ? 'kx-now' : ''))
				);
				// Close on the disc for most lines, over to the column for every third.
				const reading = row % 3 === 2;
				// Every other section the desk is laid the other way round.
					const flip = sectionsOf(tl)[row] % 2;
					table.toggleAttribute('data-flip', !!flip);
					cam.x.aim(reading ? (flip ? 5 : -5) : 0);
				cam.s.aim(reading ? 1.06 : 1 + (row % 2) * 0.03);
				cam.r.aim(row % 2 ? 1.4 : -1.4);
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm)
					el.animate([{ opacity: 0, scale: 1.7, filter: 'blur(0.12em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 340, delay: tl.timed ? 0 : k * paced(spans.length, w.end - w.start), easing: spring(), fill: 'backwards' });
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame(dt) {
			const [x, s, r] = [cam.x, cam.s, cam.r].map((c) => step(c, dt, calm));
			table.style.transform = `translateX(${x}cqw) rotate(${r}deg) scale(${s})`;
		}
	};
}
