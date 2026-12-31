import { drawOut } from '../core.ts';
import { DRAWN, OUT, fit, hold, make, spring, type Room, type Scene } from './common.ts';

const TILT = [-6, 3.5, 0, -2.5, 5];

export function sorot({ host, tl, light, calm }: Room): Scene {
	const beam = host.appendChild(make('div', '', 'kx-beam'));
	let lit: HTMLElement | undefined;
	let ink: HTMLElement | undefined;
	let shown = -1;
	let age = 0;
	let lasts = 600;
	return {
		show(i) {
			if (i < 0) return;
			if (i === shown) return ink;
			shown = i;
			const w = tl.words[i];
			const old = lit;
			old
				?.animate(
					[{ opacity: 0.2 }, { opacity: 0, scale: calm || light ? 1 : 2.4, filter: calm || light ? 'none' : 'blur(1cqh)' }],
					{ duration: 90, easing: 'cubic-bezier(.5,0,1,.6)', fill: 'forwards' }
				)
				.finished.then(() => old.remove(), () => old.remove());
			lit = make('span', '', `kx-lit kx-tint-${w.row % 4}`);
			ink = lit.appendChild(make('i', w.held ? drawOut(w.text, DRAWN) : w.text));
			beam.append(lit);
			fit(lit, host, 0.6);
			ink.textContent = w.text;
			lit.style.rotate = `${calm ? 0 : TILT[w.n % TILT.length]}deg`;
			age = 0;
			lasts = Math.max(400, w.end - w.start);
			if (!calm)
				lit.animate(
					[
						{ opacity: 0, scale: 0.35, translate: `${w.n % 2 ? 10 : -10}cqw 0`, filter: light ? 'none' : 'blur(0.1em)' },
						{ opacity: 1, filter: 'blur(0)' }
					],
					{ duration: Math.max(240, Math.min(580, lasts)), easing: lasts < 260 ? OUT : spring() }
				);
			return ink;
		},
		frame(dt, _bloom, speed = 1) {
			age += dt * Math.max(0.5, Math.min(2, speed));
			if (ink && tl.words[shown]?.held && !calm) hold(ink, tl.words[shown].text, age);
			const near = calm ? 1 : 1 + 0.14 * Math.min(1, (age * 1000) / lasts);
			beam.style.transform = `perspective(120cqh) rotateY(${calm ? 0 : (shown % 2 ? 1 : -1) * 8 * (near - 1) * 6}deg) scale(${near})`;
		}
	};
}