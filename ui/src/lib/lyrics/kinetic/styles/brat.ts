import { OUT, make, type Room, type Scene } from './common.ts';

const GREEN = ['#8ace00', '#0c0f02'] as const;
const WHITE = ['#f4f3ee', '#10100e'] as const;
const PAIRS = [
	GREEN,
	WHITE,
	['#ff5c9f', '#22000f'],
	GREEN,
	['#0c0c0c', '#8ace00'],
	WHITE,
	GREEN,
	['#2233ee', '#f2f3ff'],
	WHITE,
	['#ff5a14', '#1c0600'],
	GREEN,
	['#c8a6ff', '#190635'],
	WHITE,
	['#ffe11f', '#161300']
] as const;
const WIPES = ['inset(0 100% 0 0)', 'inset(100% 0 0 0)'] as const;

export function brat({ host, tl, calm }: Room): Scene {
	let field: HTMLElement | undefined;
	let row = -1;
	let spans: HTMLElement[] = [];
	let alive = true;
	const stage = host.closest<HTMLElement>('.kx-stage');
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				const old = field;
				const [back, ink] = PAIRS[row % PAIRS.length];
				const texts = tl.timed ? tl.rows[row].map((x) => x.text.trim()) : tl.rows[row][0].text.split(/\s+/);
				field = host.appendChild(make('div', '', 'kx-brat'));
				field.style.background = back;
				field.style.color = ink;
				const line = field.appendChild(make('p', ''));
				spans = texts.map((text) => make('span', text));
				line.append(...spans.flatMap((el) => [el, ' ']));
				const card = host.dataset.look === 'stiker';
				const [wide, high] = card ? [field.clientWidth * 0.84, field.clientHeight * 0.76] : [host.clientWidth * 0.78, host.clientHeight * 0.62];
				for (let k = 0; k < 3; k++) {
					const overW = (line.scrollWidth * 0.84) / Math.max(1, wide);
					const overH = line.offsetHeight / Math.max(1, high);
					const over = Math.max(overW, overH);
					if (over <= 1.01) break;
					const factor = overW >= overH ? overW : Math.sqrt(overH);
					line.style.fontSize = `${parseFloat(getComputedStyle(line).fontSize) / Math.max(1.04, factor)}px`;
				}
				const ms = calm || !old ? 0 : 260;
				const field_row = row;
				const currentField = field;
				const done = () => {
					old?.remove();
					if (alive && row === field_row && currentField.isConnected) {
						stage?.style.setProperty('--kx-brat-ink', ink);
					}
				};
				field
					.animate([{ clipPath: WIPES[row % WIPES.length] }, { clipPath: 'inset(0 0 0 0)' }], {
						duration: ms,
						easing: 'cubic-bezier(.75,0,.15,1)'
					})
					.finished.then(done, done);
				line.animate([{ scale: '1.22 1.22', filter: 'blur(0.22em)' }, { scale: '1 1', filter: 'blur(0.028em)' }], { duration: ms, easing: OUT });
			}
			spans.forEach((el, k) => {
				const hit = i >= 0 && (!tl.timed || k <= w.n);
				if (hit && !el.classList.contains('kx-hit') && !calm)
					el.animate([{ filter: 'blur(0.1em)' }, { filter: 'blur(0)' }], { duration: 200, easing: OUT });
				el.classList.toggle('kx-hit', hit);
			});
			return undefined;
		},
		frame() {},
		destroy() {
			alive = false;
			field = undefined;
			spans = [];
		}
	};
}