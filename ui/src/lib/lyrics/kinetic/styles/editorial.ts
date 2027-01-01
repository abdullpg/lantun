import { Spring } from '../core.ts';
import { fit, make, step, type Room, type Scene } from './common.ts';

/** Set like a magazine column: each word turns up from under its own line as it is sung. */
export function editorial({ host, tl, calm }: Room): Scene {
	const column = make('div', '', 'kx-column');
	const spans: HTMLElement[] = [];
	const lines = tl.rows.map((row) => {
		const p = make('p', '');
		for (const w of row) {
			const slot = make('span', '', 'kx-slot');
			// A held word is set in the italic serif: the singer's stress, not a guess at the meaning.
			const roll = make('span', w.text, w.held ? 'kx-roll kx-held' : 'kx-roll');
			// The turn takes as long as the word does.
			roll.style.transitionDuration = `${calm ? 0 : Math.max(200, Math.min(700, w.end - w.start))}ms`;
			slot.append(roll);
			spans.push(roll);
			p.append(slot, ' ');
		}
		column.append(p);
		return p;
	});
	host.append(column);
	for (const el of spans) fit(el, host, 0.76);
	const scroll = new Spring(0, 90, 18);
	let first = true;
	return {
		show(i) {
			const row = tl.words[Math.max(0, i)].row;
			lines.forEach((p, n) => {
				p.classList.toggle('kx-now', n === row);
				p.classList.toggle('kx-next', n === row + 1);
			});
			spans.forEach((el, k) => el.classList.toggle('kx-hit', k <= i));
			scroll.follow(host.clientHeight * 0.48 - (lines[row].offsetTop + lines[row].offsetHeight / 2), host.clientHeight * 0.7, 0.05, first);
			first = false;
			return i >= 0 ? spans[i] : undefined;
		},
		frame(dt) {
			column.style.transform = `translateY(${step(scroll, dt, calm)}px)`;
		}
	};
}
