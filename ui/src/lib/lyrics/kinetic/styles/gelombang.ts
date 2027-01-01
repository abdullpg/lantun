// Moving line waves behind the words, a new landscape each section, and the words two at a time: the
// one being sung large, the one before it shrinking away above.
import { sectionsOf } from '../core.ts';
import { OUT, fit, lean, make, spring, type Room, type Scene } from './common.ts';

/** `hue` is the cover's: the sea is lit in the song's own colours. */
type Draw = (g: CanvasRenderingContext2D, w: number, h: number, t: number, hue: number) => void;

const trace = (g: CanvasRenderingContext2D, from: number, to: number, step: number, point: (s: number) => [number, number]) => {
	g.beginPath();
	for (let s = from; s <= to; s += step) g.lineTo(...point(s));
	g.stroke();
};

/** Lines that run across and turn down at a corner, one inside the other, shivering. */
const corners: Draw = (g, w, h, t, hue) => {
	// A light pool under the words and a deep one over the corner, both wandering.
	for (const [cx, cy, lc] of [[0.16, 0.7, `0.7 0.09 ${hue + 40}`], [0.84, 0.18, `0.48 0.11 ${hue}`]] as const) {
		const x = w * (cx + Math.sin(t * 0.19 + cy * 7) * 0.08);
		const light = g.createRadialGradient(x, h * cy, 0, x, h * cy, w * 0.52);
		light.addColorStop(0, `oklch(${lc} / 0.42)`);
		light.addColorStop(1, `oklch(${lc} / 0)`);
		g.fillStyle = light;
		g.fillRect(0, 0, w, h);
	}
	g.strokeStyle = 'rgb(233 228 212 / 0.85)';
	g.lineWidth = h * 0.0032;
	const gap = h / 34;
	for (let i = 0; i < 40; i++) {
		const x = w * 0.2 + i * gap * 1.3;
		const y = h * 0.96 - i * gap;
		const turn = x + (h - y);
		trace(g, 0, turn, 9, (s) => {
			const wave = Math.sin(s * 0.022 + t * 1.7 + i * 0.3) * gap * 0.55 * Math.exp(-(((s - x) / (w * 0.14)) ** 2));
			return s < x ? [s, y + wave] : [x + wave, y + (s - x)];
		});
	}
};

/** Contour lines over hills, blue light pooling in the hollows. */
const hills: Draw = (g, w, h, t, hue) => {
	for (const [cx, cy, r, a] of [[0.62, 0.32, 0.34, 0.55], [0.82, 0.74, 0.28, 0.45], [0.2, 0.88, 0.3, 0.3]]) {
		const x = w * (cx + Math.sin(t * 0.23 + cy * 9) * 0.05);
		const light = g.createRadialGradient(x, h * cy, 0, x, h * cy, w * r);
		light.addColorStop(0, `oklch(0.48 0.12 ${hue} / ${a})`);
		light.addColorStop(1, `oklch(0.48 0.12 ${hue} / 0)`);
		g.fillStyle = light;
		g.fillRect(0, 0, w, h);
	}
	for (let i = 0; i < 46; i++) {
		// As on a printed map: every fifth line is drawn heavier.
		g.strokeStyle = `rgb(214 224 255 / ${i % 5 ? 0.22 : 0.62})`;
		g.lineWidth = h * (i % 5 ? 0.0012 : 0.0028);
		const base = h * (0.12 + i * 0.021);
		trace(g, 0, w, 12, (x) => {
			const hill = Math.exp(-(((x - w * (0.36 + Math.sin(t * 0.17) * 0.06)) / (w * 0.16)) ** 2)) + 0.7 * Math.exp(-(((x - w * 0.78) / (w * 0.12)) ** 2));
			return [x, base - hill * h * 0.17 * Math.sin((i / 46) * Math.PI) + Math.sin(x * 0.0065 + t * 0.9 + i * 0.17) * h * 0.022];
		});
	}
};

/** Northern lights over a sea of wire, in sea colours: neon green and magenta read as a template. */
const aurora: Draw = (g, w, h, t, hue) => {
	const horizon = h * 0.46;
	for (let k = 0; k < 22; k++) {
		const x = ((k + 0.5) / 22) * w + Math.sin(t * 0.31 + k * 2.1) * w * 0.03;
		const tall = horizon * (0.55 + 0.4 * Math.sin(t * 0.5 + k * 1.7));
		// A soft curtain, not a bar: a round glow stretched tall, fading on every side.
		const tint = `0.7 0.09 ${k % 5 ? hue : hue + 50}`;
		g.save();
		g.translate(x, horizon - tall * 0.38);
		g.scale(w * 0.075, tall * 0.7);
		const sky = g.createRadialGradient(0, 0.3, 0, 0, 0, 1);
		sky.addColorStop(0, `oklch(${tint} / 0.34)`);
		sky.addColorStop(1, `oklch(${tint} / 0)`);
		g.fillStyle = sky;
		g.fillRect(-1, -1, 2, 2);
		g.restore();
	}
	g.lineWidth = h * 0.0018;
	for (let i = 1; i <= 34; i++) {
		const near = (i / 34) ** 2;
		g.strokeStyle = `rgb(${170 + 60 * near} ${190 + 50 * near} ${225 + 25 * near} / ${0.2 + 0.6 * near})`;
		trace(g, 0, w, 10, (x) => {
			const u = (x - w / 2) / (0.25 + near);
			return [x, horizon + near * (h - horizon) + (Math.sin(u * 0.02 + t * 1.1 + i) + Math.sin(u * 0.047 - t * 0.7 + i * 2.3)) * h * 0.022 * near];
		});
	}
};

const SCAPES: [Draw, string][] = [
	[corners, '#ece6d4'],
	[hills, '#d8f4ff'],
	[aurora, '#e6f4f0']
];

// Every line frames the sea anew and takes its own place on it: [where the words stand, zoom, turn].
const SHOTS = [['left', 1, 0], ['mid', 1.24, -4], ['right', 1.14, 3], ['left', 1.34, 2], ['mid', 1.08, 0]] as const;

export function gelombang({ host, tl, light, calm }: Room): Scene {
	const sea = host.appendChild(make('div', '', 'kx-sea'));
	const canvas = sea.appendChild(document.createElement('canvas'));
	const sharp = light ? 0.7 : Math.min(1.25, window.devicePixelRatio || 1);
	canvas.width = Math.max(1, Math.round(sea.clientWidth * sharp));
	canvas.height = Math.max(1, Math.round(sea.clientHeight * sharp));
	const g = canvas.getContext('2d')!;
	const pair = sea.appendChild(make('div', '', tl.timed ? 'kx-pair' : 'kx-pair kx-long'));
	const before = pair.appendChild(make('p', '', 'kx-prev'));
	const now = pair.appendChild(make('p', '', 'kx-cur'));
	let scape = SCAPES[0];
	let t = 0;
	let at = -2;
	let row = -1;
	/** Seconds until the next picture: the sea drifts slowly, and a whole canvas of light is dear. */
	let due = 0;
	const paint = () => {
		g.clearRect(0, 0, canvas.width, canvas.height);
		scape[0](g, canvas.width, canvas.height, t, Number(getComputedStyle(host).getPropertyValue('--kx-h')) || 230);
	};
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			const next = SCAPES[sectionsOf(tl)[w.row] % SCAPES.length];
			if (next !== scape) due = 0;
			scape = next;
			pair.style.color = scape[1];
			lean(pair, w.row);
			if (w.row !== row) {
				row = w.row;
				const [side, zoom, turn] = SHOTS[row % SHOTS.length];
				pair.dataset.side = side;
				canvas.style.transform = calm ? '' : `scale(${zoom}) rotate(${turn}deg)`;
			}
			if (i < 0 || i === at) return undefined;
			const old = tl.words[at];
			at = i;
			const text = (x: { text: string }) => x.text;
			// The same words again, as a refrain has them, would stand twice on top of each other.
			before.textContent = old && text(old) !== text(w) ? text(old) : '';
			now.textContent = text(w);
			now.style.fontSize = '';
			if (tl.timed) fit(now, host, 0.82);
			if (!calm) {
				// The pair changes sideways, never up and down; every third line it is a focus pull
				// where the words stand instead of a carry.
				if (row % 3 === 1) {
					before.animate([{ scale: 2.2, opacity: 1, filter: 'blur(0)' }, { scale: 1, opacity: 0.72, filter: 'blur(0.1em)' }], { duration: 340, easing: OUT });
					now.animate([{ scale: 0.45, opacity: 0, filter: 'blur(0.18em)' }, { scale: 1, opacity: 1, filter: 'blur(0)' }], { duration: 460, easing: spring() });
				} else {
					const dir = row % 2 ? -1 : 1;
					before.animate([{ translate: `${dir * -0.6}em 0`, scale: 2.2, opacity: 1 }, { translate: '0 0', scale: 1, opacity: 0.72 }], { duration: 340, easing: OUT });
					now.animate([{ translate: `${dir * 0.5}em 0`, scale: 0.45, opacity: 0, filter: 'blur(0.18em)' }, { translate: '0 0', scale: 1, opacity: 1, filter: 'blur(0)' }], {
						duration: 460,
						easing: spring()
					});
				}
			}
			return now;
		},
		frame(dt) {
			if (!calm) t += dt;
			if ((due -= dt) > 0) return;
			// A little short of a thirtieth, so a 60 Hz screen paints every other frame, not every third.
			due = 1 / 30 - 0.004;
			paint();
		}
	};
}
