// Plain white and heavy type: komposisi tipografi berjarak rapi anti-tumpuk; baris lama dilempar
// ke atas sambil menyebar natural, baris baru masuk mulus dengan blur terkalibrasi & kamera halus.
import { Spring, stressed } from '../core.ts';
import { OUT, make, spring, step, type Room, type Scene } from './common.ts';

const TURNS = [0, -4, 3.5, -2, 5, -3.5, 2.5, 0];

export function tipo({ host, tl, light, calm }: Room): Scene {
	const table = host.appendChild(make('div', '', 'kx-type'));
	const cam = {
		r: new Spring(0, 62, 14),
		s: new Spring(1, 56, 13),
		y: new Spring(0, 68, 15)
	};
	const marked = stressed(tl);
	let block: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;

	const tossUp = (old: HTMLElement) => {
		if (calm) {
			old.remove();
			return;
		}
		const children = [...old.children] as HTMLElement[];
		const mid = (children.length - 1) / 2;
		children.forEach((el, k) => {
			const spread = (k - mid) * 4.5;
			const lift = -26 - Math.abs(k - mid) * 4 - (k % 2) * 6;
			const spin = (k - mid) * 4 + (k % 2 ? 5 : -5);
			el.animate(
				[
					{ opacity: 1, transform: 'translate3d(0, 0, 0) rotate(0deg) scale(1)', filter: 'blur(0)' },
					{
						opacity: 0,
						transform: `translate3d(${spread.toFixed(1)}cqw, ${lift.toFixed(1)}cqh, 0) rotate(${spin.toFixed(1)}deg) scale(0.92)`,
						filter: light ? 'none' : 'blur(0.08em)'
					}
				],
				{
					duration: 420,
					delay: Math.min(80, k * 18),
					easing: 'cubic-bezier(.45,0,.2,1)',
					fill: 'forwards'
				}
			);
		});
		old.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 480, fill: 'forwards' })
			.finished.then(() => old.remove(), () => old.remove());
	};

	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				if (block) tossUp(block);
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				block = table.appendChild(make('div', '', 'kx-compose'));
				spans = texts.map((text, k) => {
					const mark = marked.has(tl.rows[row][k]) ? ' kx-burst' : '';
					return block!.appendChild(make('span', text, `kx-t kx-t-${(k + row) % 5}${mark}`));
				});
				const over = Math.max(
					block.offsetHeight / (host.clientHeight * 0.7),
					Math.max(block.offsetWidth, ...spans.map((el) => el.offsetWidth)) / (host.clientWidth * 0.74)
				);
				if (over > 1) block.style.fontSize = `${parseFloat(getComputedStyle(block).fontSize) / over}px`;

				const nextTurn = TURNS[row % TURNS.length];
				cam.r.aim(nextTurn);
				cam.s.x = 0.94;
				cam.s.aim(1);
				cam.y.x = 3.5;
				cam.y.aim(0);
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm) {
					const shiftX = k % 2 ? 0.55 : -0.55;
					el.animate(
						[
							{
								opacity: 0,
								transform: `translate3d(${shiftX}em, 0.7em, 0) scale(0.9)`,
								filter: light ? 'none' : 'blur(0.06em)'
							},
							{ opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0)' }
						],
						{
							duration: 360,
							delay: tl.timed ? 0 : k * 75,
							easing: k % 2 ? spring() : OUT,
							fill: 'backwards'
						}
					);
				}
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame(dt) {
			const r = step(cam.r, dt, calm);
			const s = step(cam.s, dt, calm);
			const y = step(cam.y, dt, calm);
			table.style.transform = `translate3d(0, ${y.toFixed(2)}cqh, 0) rotate(${r.toFixed(2)}deg) scale(${s.toFixed(4)})`;
		}
	};
}