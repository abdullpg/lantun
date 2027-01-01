import { Spring } from '../core.ts';
import { make, step, type Room, type Scene } from './common.ts';

/** The song as running text, a marker growing along the line being sung. */
export function paragraph({ host, tl, calm }: Room): Scene {
	const p = make('div', '', 'kx-para');
	const spans = tl.words.map((w) => make('span', w.text));
	// A line wraps over two rows at most in practice; three leaves room for a long one.
	const marks = [0, 1, 2].map(() => ({
		el: make('div', '', 'kx-mark'), x: new Spring(0), y: new Spring(0), w: new Spring(0), up: false
	}));
	// The spaces sit between the spans, so the marker stops where its last word does.
	p.append(...marks.map((m) => m.el), ...spans.flatMap((el) => [el, ' ']));
	host.append(p);
	const scroll = new Spring(0, 90, 19);
	let first = true;
	return {
		show(i) {
			const at = Math.max(0, i);
			const row = tl.words[at].row;
			const rows: { top: number; left: number; w: number; h: number }[] = [];
			// All the classes first, then all the measuring: taken in turn, each word was a layout of its own.
			spans.forEach((el, k) => {
				const same = tl.words[k].row === row;
				el.classList.toggle('kx-line', same);
				el.classList.toggle('kx-hit', same && k <= i);
			});
			spans.forEach((el, k) => {
				if (tl.words[k].row !== row || k > i) return;
				const r = rows.find((r) => r.top === el.offsetTop);
				if (r) r.w = el.offsetLeft + el.offsetWidth - r.left;
				else rows.push({ top: el.offsetTop, left: el.offsetLeft, w: el.offsetWidth, h: el.offsetHeight });
			});
			marks.forEach((m, n) => {
				const r = rows[n];
				if (!r) {
					m.w.aim(0);
					m.up = false;
					return;
				}
				// A new mark starts where it belongs, an old one stretches.
				if (!m.up) [m.x.x, m.y.x, m.w.x, m.up] = [r.left, r.top, 0, true];
				m.x.aim(r.left - 5);
				m.y.aim(r.top);
				m.w.aim(r.w + 10);
				m.el.style.height = `${r.h}px`;
			});
			scroll.follow(-(spans[at].offsetTop + spans[at].offsetHeight / 2), host.clientHeight * 0.7, 0.1, first);
			first = false;
			return i >= 0 ? spans[at] : undefined;
		},
		frame(dt) {
			p.style.transform = `translateY(${step(scroll, dt, calm)}px)`;
			for (const m of marks) {
				m.el.style.transform = `translate(${step(m.x, dt, calm)}px,${step(m.y, dt, calm)}px) scaleX(${Math.max(0, step(m.w, dt, calm)) / 100})`;
				// Shrunk to nothing it still showed as a thin line beside the text.
				m.el.style.opacity = m.w.x < 3 ? '0' : '';
			}
		}
	};
}
