// One huge word at a time, lit on black: it flies in, the camera keeps closing on it, and leaving it
// goes straight through.
import { drawOut } from '../core.ts';
import { DRAWN, OUT, fit, hold, make, spring, type Room, type Scene } from './common.ts';

/** Degrees each word of a line leans, so no two in a row sit alike. */
const TILT = [-7, 4, 0, -3, 6];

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
			// Gone fast, and dimmed from the start: two words never read on top of each other.
			old?.animate([{ opacity: 0.2 }, { opacity: 0, scale: calm || light ? 1 : 2.8, filter: calm || light ? 'none' : 'blur(1.4cqh)' }], {
				duration: 80,
				easing: 'cubic-bezier(.5,0,1,.6)',
				fill: 'forwards'
			}).finished.then(() => old.remove(), () => {});
			lit = make('span', '', `kx-lit kx-tint-${w.row % 4}`);
			ink = lit.appendChild(make('i', w.held ? drawOut(w.text, DRAWN) : w.text));
			beam.append(lit);
			// The camera closes in by up to a sixth and the lens widens the edges: room is left for both.
			fit(lit, host, 0.6);
			ink.textContent = w.text;
			lit.style.rotate = `${calm ? 0 : TILT[w.n % TILT.length]}deg`;
			age = 0;
			lasts = Math.max(400, w.end - w.start);
			if (!calm)
				lit.animate([{ opacity: 0, scale: 0.3, translate: `${w.n % 2 ? 12 : -12}cqw 0`, filter: 'blur(0.14em)' }, { opacity: 1, filter: 'blur(0)' }], {
					duration: Math.max(260, Math.min(620, lasts)),
					easing: lasts < 260 ? OUT : spring()
				});
			return ink;
		},
		frame(dt) {
			age += dt;
			if (ink && tl.words[shown]?.held && !calm) hold(ink, tl.words[shown].text, age);
			// The camera keeps closing in, and swings a little, for as long as the word lasts.
			const near = calm ? 1 : 1 + 0.16 * Math.min(1, (age * 1000) / lasts);
			beam.style.transform = `perspective(120cqh) rotateY(${calm ? 0 : (shown % 2 ? 1 : -1) * 9 * (near - 1) * 6}deg) scale(${near})`;
		}
	};
}
