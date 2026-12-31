import { Spring } from '../core.ts';
import { make, step, type Room, type Scene } from './common.ts';

/** Set like a magazine column: each word turns up from under its own line as it is sung. */
export function editorial({ host, tl, calm }: Room): Scene {
	const column = make('div', '', 'kx-column');
	const spans: HTMLElement[] = [];
	const lines = tl.rows.map((row) => {
		const p = make('p', '');
		for (const w of row) {
			const slot = make('span', '', 'kx-slot');
			const roll = make('span', w.text, w.held ? 'kx-roll kx-held' : 'kx-roll');
			roll.style.transitionDuration = `${calm ? 0 : Math.max(200, Math.min(700, w.end - w.start))}ms`;
			slot.append(roll);
			spans.push(roll);
			p.append(slot, ' ');
		}
		column.append(p);
		return p;
	});
	host.append(column);
	// Read-all lalu write-all dalam 1 layout pass (menghilangkan ratusan forced reflow saat mount).
	const maxW = host.clientWidth * 0.76;
	if (maxW > 0) {
		const basePx = parseFloat(getComputedStyle(column).fontSize) || 0;
		const heldPx = basePx * 1.14;
		const widths = spans.map((el) => el.offsetWidth);
		for (let k = 0; k < spans.length; k++) {
			const over = widths[k] / maxW;
			if (over > 1 && basePx > 0) {
				const px = (spans[k].classList.contains('kx-held') ? heldPx : basePx) / over;
				spans[k].style.fontSize = `${px}px`;
			}
		}
	}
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