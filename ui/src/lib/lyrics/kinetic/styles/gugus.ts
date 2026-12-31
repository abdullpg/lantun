// Gugus / Cluster (referensi tumpukan 3D solid -> hollow outline): kata aktif tampil putih solid
// besar di depan, lalu saat kata baru datang, kata yang sama bermorfosis dari terisi menjadi
// border/outline saja sambil mundur ke atas-belakang dengan motion blur + depth of field.
// Di bawahnya tampil baris lirik utuh dengan highlight progres kata.
import { paced } from '../core.ts';
import { OUT, fit, make, spring, type Room, type Scene } from './common.ts';

const clean = (t: string) => t.replace(/^["“'(]+|[,;:."”')]+$/g, '') || t;
const MAX_TRAIL = 3;

export function gugus({ host, tl, light, calm }: Room): Scene {
	const root = host.appendChild(make('div', '', 'kx-gugus'));
	root.appendChild(make('i', '', 'kx-gugus-wash'));
	const stage = root.appendChild(make('div', '', 'kx-gugus-stage'));
	const stack = stage.appendChild(make('div', '', 'kx-gugus-stack'));
	const subLine = stage.appendChild(make('p', '', 'kx-gugus-line'));

	let trail: { el: HTMLElement; age: number }[] = [];
	let subSpans: HTMLElement[] = [];
	let shownWord = -1;
	let shownRow = -1;
	let curWords: string[] = [];
	let paceStepIdx = -1;
	let paceStart = 0;
	let paceMs = 260;
	let clock = 0;

	const pushWord = (text: string) => {
		// Mundurkan semua kata yang sudah ada: kata age=0 bermorfosis solid -> outline!
		const kept: typeof trail = [];
		for (const item of trail) {
			item.age += 1;
			if (item.age > MAX_TRAIL) {
				if (calm) item.el.remove();
				else {
					item.el.dataset.age = 'gone';
					item.el
						.animate([{ opacity: 0.2 }, { opacity: 0, transform: 'translate3d(0, -82%, -460px) scale(0.76)' }], {
							duration: 320,
							easing: OUT,
							fill: 'forwards'
						})
						.finished.then(() => item.el.remove(), () => item.el.remove());
				}
			} else {
				item.el.dataset.age = String(item.age);
				kept.push(item);
			}
		}
		trail = kept;

		const el = make('span', clean(text), 'kx-gugus-word');
		el.dataset.age = '0';
		stack.append(el);
		fit(el, host, 0.82);
		if (!calm) {
			el.animate(
				[
					{
						opacity: 0,
						transform: 'translate3d(0, 14%, 90px) scale(1.16)',
						filter: light ? 'none' : 'blur(7px)'
					},
					{ opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0)' }
				],
				{ duration: 340, easing: spring(), fill: 'both' }
			);
		}
		trail.push({ el, age: 0 });
		return el;
	};

	const buildSub = (row: number) => {
		curWords = tl.timed ? tl.rows[row].map((w) => w.text) : tl.rows[row][0].text.trim().split(/\s+/).filter(Boolean);
		subSpans = curWords.map((t) => make('span', t));
		subLine.replaceChildren(...subSpans.flatMap((s) => [s, ' ']));
		if (!calm) {
			subLine.animate([{ opacity: 0, translate: '0 0.6em' }, { opacity: 1, translate: '0 0' }], {
				duration: 280,
				easing: OUT
			});
		}
	};

	const syncSub = (upto: number) => {
		subSpans.forEach((s, k) => s.classList.toggle('kx-hit', k <= upto));
	};

	return {
		show(i) {
			if (i < 0) return undefined;
			const w = tl.words[i];
			const jumped = shownWord >= 0 && Math.abs(i - shownWord) > 2;
			if (jumped) {
				stack.replaceChildren();
				trail = [];
			}
			if (w.row !== shownRow) {
				shownRow = w.row;
				buildSub(shownRow);
				if (!tl.timed) {
					paceStart = clock;
					paceStepIdx = 0;
					paceMs = Math.max(180, paced(curWords.length, Math.max(900, w.end - w.start)));
					const el = pushWord(curWords[0] ?? w.text);
					syncSub(calm ? curWords.length - 1 : 0);
					shownWord = i;
					return el;
				}
			}
			if (tl.timed && i !== shownWord) {
				shownWord = i;
				const el = pushWord(w.text);
				syncSub(w.n);
				return el;
			}
			shownWord = i;
			return trail[trail.length - 1]?.el;
		},
		frame(dt, bloom = 0, speed = 1) {
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			clock += sdt;
			if (!calm) {
				const sway = Math.sin(clock * 0.55) * 0.55;
				stack.style.transform = `translate3d(${sway.toFixed(2)}%, 0, 0) scale(${(1 + bloom * 0.025).toFixed(4)})`;
			}
			if (!tl.timed && !calm && shownRow >= 0 && curWords.length > 1) {
				const idx = Math.min(curWords.length - 1, Math.floor(((clock - paceStart) * 1000) / paceMs));
				if (idx > paceStepIdx) {
					paceStepIdx = idx;
					pushWord(curWords[idx]);
					syncSub(idx);
				}
			}
		},
		destroy() {
			trail = [];
			subSpans = [];
		}
	};
}