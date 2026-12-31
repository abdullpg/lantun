// A burnt disc on a desk: key-light + subtle optical flare, kertas lirik turun dari atas,
// piringan berputar bersama lirik, dan perpindahan sisi (flip) bergeser mulus lewat transform.
import { Spring, paced, sectionsOf } from '../core.ts';
import { OUT, make, spring, step, type Room, type Scene, fadeAway, focusIn } from './common.ts';

const SHOWN = 9;

export function cd({ host, tl, calm, title, artist }: Room): Scene {
	const table = host.appendChild(make('div', '', 'kx-table'));
	const disc = table.appendChild(make('div', '', 'kx-cd'));
	const rotor = disc.appendChild(make('div', '', 'kx-cd-rotor'));
	rotor.append(make('i', '', 'kx-cd-grooves'), make('i', '', 'kx-cd-shine'), make('i', '', 'kx-cd-art'));
	disc.append(make('b', title, 'kx-cd-name'));
	const hand = disc.appendChild(make('p', '', 'kx-scrawl'));

	const side = table.appendChild(make('div', '', 'kx-sheet'));
	side.append(make('h4', 'Lyrics'));
	const column = side.appendChild(make('div', '', 'kx-lines'));
	const by = side.appendChild(make('div', '', 'kx-by'));
	by.append(make('b', artist), make('span', title));

	// Pencahayaan meja + flare optik lembut di atas piringan & kertas.
	table.append(make('i', '', 'kx-cd-light'), make('i', '', 'kx-cd-flare'));

	// Animasi masuk: kertas lirik turun halus dari atas, piringan berputar masuk bersama liriknya.
	if (!calm) {
		side.animate(
			[
				{ opacity: 0, translate: '0 -34cqh', filter: 'blur(0.14em)' },
				{ opacity: 1, translate: '0 0', filter: 'blur(0)' }
			],
			{ duration: 680, easing: spring(), fill: 'backwards' }
		);
		disc.animate(
			[
				{ opacity: 0, scale: 0.84, rotate: '-95deg' },
				{ opacity: 1, scale: 1, rotate: '0deg' }
			],
			{ duration: 760, easing: OUT, fill: 'backwards' }
		);
	}

	const cam = { x: new Spring(0, 44, 11), s: new Spring(1, 36, 10), r: new Spring(0, 32, 10) };
	const spinKick = new Spring(0, 75, 14);
	let spans: HTMLElement[] = [];
	let row = -1;
	let lastFlip = -1;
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
				const wide = Math.max(...spans.map((el) => el.offsetWidth)) / Math.max(1, hand.clientWidth);
				if (wide > 1) hand.style.fontSize = `${parseFloat(getComputedStyle(hand).fontSize) / wide}px`;
				focusIn(hand, calm);

				// Piringan & tulisan ikut memberi impuls putaran halus setiap baris baru masuk.
				if (!calm) {
					spinKick.x = row % 2 ? -14 : 14;
					spinKick.aim(row % 2 ? -5 : -8);
				}

				const from = Math.max(0, Math.min(row - 4, tl.rows.length - SHOWN));
				column.replaceChildren(
					...tl.rows.slice(from, from + SHOWN).map((_, k) => make('p', text(from + k), from + k === row ? 'kx-now' : ''))
				);

				const reading = row % 3 === 2;
				const flip = sectionsOf(tl)[row] % 2;
				if (flip !== lastFlip) {
					lastFlip = flip;
					table.toggleAttribute('data-flip', !!flip);
				}
				cam.x.aim(reading ? (flip ? 4.5 : -4.5) : 0);
				cam.s.aim(reading ? 1.06 : 1 + (row % 2) * 0.03);
				cam.r.aim(row % 2 ? 1.3 : -1.3);
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm)
					el.animate(
						[
							{ opacity: 0, scale: 1.45, filter: 'blur(0.09em)' },
							{ opacity: 1, scale: 1, filter: 'blur(0)' }
						],
						{
							duration: 320,
							delay: tl.timed ? 0 : k * paced(spans.length, w.end - w.start),
							easing: spring(),
							fill: 'backwards'
						}
					);
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame(dt) {
			const [x, s, r] = [cam.x, cam.s, cam.r].map((c) => step(c, dt, calm));
			table.style.transform = `translate3d(${x.toFixed(2)}cqw, 0, 0) rotate(${r.toFixed(2)}deg) scale(${s.toFixed(4)})`;
			if (!calm) hand.style.rotate = `${step(spinKick, dt, calm).toFixed(2)}deg`;
		}
	};
}