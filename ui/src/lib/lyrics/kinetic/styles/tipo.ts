// Plain white and heavy type: a line is composed word by word (a black block, a red condensed word,
// a great outlined serif behind), and the whole composition turns as it goes.
import { Spring, stressed } from '../core.ts';
import { OUT, make, spring, step, type Room, type Scene } from './common.ts';

/** Where the composition turns to, line by line: once in a while right over. */
const TURNS = [0, -7, 5, 0, 180, -4, 8, -90];

export function tipo({ host, tl, calm }: Room): Scene {
	const table = host.appendChild(make('div', '', 'kx-type'));
	const cam = { r: new Spring(0, 46, 11), s: new Spring(1, 40, 10) };
	const marked = stressed(tl);
	let block: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	let turn = 0;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				const old = block;
				old?.animate([{}, { opacity: 0, translate: '-40cqw 0', rotate: '-12deg' }], { duration: calm ? 0 : 320, easing: 'cubic-bezier(.6,0,1,.6)', fill: 'forwards' })
					.finished.then(() => old.remove(), () => {});
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				block = table.appendChild(make('div', '', 'kx-compose'));
				spans = texts.map((text, k) => {
					const mark = marked.has(tl.rows[row][k]) ? ' kx-burst' : '';
					return block!.appendChild(make('span', text, `kx-t kx-t-${(k + row) % 5}${mark}`));
				});
				const over = Math.max(block.offsetHeight / (host.clientHeight * 0.74), Math.max(block.offsetWidth, ...spans.map((el) => el.offsetWidth)) / (host.clientWidth * 0.72));
				if (over > 1) block.style.fontSize = `${parseFloat(getComputedStyle(block).fontSize) / over}px`;
				turn = TURNS[row % TURNS.length];
				// Upright again after a flip, the short way round.
				cam.r.set(turn === 180 ? -20 : turn / 3);
				cam.r.aim(turn === 180 || turn === -90 ? 0 : turn);
				cam.s.set(1.18);
				cam.s.aim(1);
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm)
					el.animate(
						k % 2
							? [{ opacity: 0, translate: '-0.9em 0', rotate: '14deg', filter: 'blur(0.1em)' }, { opacity: 1, filter: 'blur(0)' }]
							: [{ opacity: 0, scale: 2.2, filter: 'blur(0.12em)' }, { opacity: 1, filter: 'blur(0)' }],
						{ duration: 420, delay: tl.timed ? 0 : k * 90, easing: k % 2 ? spring() : OUT, fill: 'backwards' }
					);
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame(dt) {
			table.style.transform = `rotate(${step(cam.r, dt, calm)}deg) scale(${step(cam.s, dt, calm)})`;
		}
	};
}
