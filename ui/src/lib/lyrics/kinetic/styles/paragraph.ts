import { Spring } from '../core.ts';
import { make, step, type Room, type Scene } from './common.ts';

type Mark = { el: HTMLElement; x: Spring; y: Spring; w: Spring; up: boolean };

/** The song as running text, a marker growing along the line being sung. */
export function paragraph({ host, tl, calm }: Room): Scene {
	const p = make('div', '', 'kx-para');
	const byRow: HTMLElement[][] = tl.rows.map(() => []);
	const spans = tl.words.map((w) => {
		const el = make('span', w.text);
		byRow[w.row].push(el);
		return el;
	});
	const makeMark = (): Mark => ({
		el: make('div', '', 'kx-mark'),
		x: new Spring(0),
		y: new Spring(0),
		w: new Spring(0),
		up: false
	});
	const marks: Mark[] = [makeMark(), makeMark(), makeMark()];
	p.append(...marks.map((m) => m.el), ...spans.flatMap((el) => [el, ' ']));
	host.append(p);
	const scroll = new Spring(0, 90, 19);
	let first = true;
	let activeRow = -1;

	const ensureMarks = (count: number) => {
		while (marks.length < count) {
			const m = makeMark();
			marks.push(m);
			p.insertBefore(m.el, spans[0] ?? null);
		}
	};

	return {
		show(i) {
			const at = Math.max(0, i);
			const w = tl.words[at];
			const row = w.row;
			// Hanya perbarui baris sebelumnya dan baris aktif (O(line) bukan O(whole song)).
			if (row !== activeRow) {
				if (activeRow >= 0) {
					for (const el of byRow[activeRow]) {
						el.classList.remove('kx-line', 'kx-hit');
					}
				}
				for (const el of byRow[row]) el.classList.add('kx-line');
				activeRow = row;
			}
			const lineSpans = byRow[row];
			const upto = i >= 0 ? w.n : -1;
			for (let k = 0; k < lineSpans.length; k++) {
				lineSpans[k].classList.toggle('kx-hit', k <= upto);
			}
			const rows: { top: number; left: number; w: number; h: number }[] = [];
			for (let k = 0; k <= upto && k < lineSpans.length; k++) {
				const el = lineSpans[k];
				const r = rows.find((x) => Math.abs(x.top - el.offsetTop) <= 2);
				if (r) r.w = el.offsetLeft + el.offsetWidth - r.left;
				else rows.push({ top: el.offsetTop, left: el.offsetLeft, w: el.offsetWidth, h: el.offsetHeight });
			}
			ensureMarks(rows.length);
			marks.forEach((m, n) => {
				const r = rows[n];
				if (!r) {
					m.w.aim(0);
					m.up = false;
					return;
				}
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
				m.el.style.opacity = m.w.x < 3 ? '0' : '';
			}
		},
		destroy() {
			marks.length = 0;
		}
	};
}