// Denyut (`../css/denyut.css`): red and black on paper, and every line gets the shot its words ask
// for (`shotOf` in `../core.ts`), never the same one twice running.
import { shotOf, type Shot } from '../core.ts';
import { make, type Room, type Scene } from './common.ts';
import { inside, key, lockup, sheet, sung, thing, turn } from './posters.ts';

const NS = 'http://www.w3.org/2000/svg';
const draw = <K extends keyof SVGElementTagNameMap>(tag: K, set: Record<string, string>, into?: Element) => {
	const el = document.createElementNS(NS, tag);
	for (const [name, value] of Object.entries(set)) el.setAttribute(name, value);
	into?.append(el);
	return el;
};
let paths = 0;
/** Type set along a path and filling it from end to end, so none of it can run off. Gives back one
 *  element a word. */
function along(svg: SVGElement, d: string, texts: string[], length: number, size: number) {
	const id = `kx-p-path-${paths++}`;
	draw('path', { id, d, fill: 'none' }, svg);
	const text = draw('text', { 'font-size': String(Math.min(size, length / (texts.join(' ').length * 0.66))) }, svg);
	const path = draw('textPath', { href: `#${id}`, textLength: String(length), lengthAdjust: 'spacingAndGlyphs' }, text);
	return texts.map((t) => {
		const word = draw('tspan', {}, path);
		word.textContent = `${t} `;
		return word;
	});
}
const beside = (into: HTMLElement, row: number) => ['a', 'b'].forEach((side, k) => thing(into, row + k, `kx-p-near kx-p-near-${side}`));
const RED: readonly Shot[] = ['jalan', 'jam'];

export function denyut(room: Room): Scene {
	const on = sheet(room, 'denyut');
	// The red that bursts over the paper for the loud shots.
	const disc = on.field.appendChild(make('i', '', 'kx-p-disc'));
	let line: HTMLElement | undefined;
	let shot: Shot | undefined;
	let spans: Element[] = [];
	return sung(room, {
		build(texts, row) {
			const { next, come } = turn(room, on.field, line, row);
			line = next;
			shot = shotOf(texts, row + (room.lap ?? 0), shot);
			next.dataset.shot = shot;
			// A loud shot grows out of the mark left on the last word; a quiet one takes the mark back.
			on.field.toggleAttribute('data-red', RED.includes(shot));
			// It fades where it stands: shrinking back would sweep it across the new words.
			disc.style.opacity = RED.includes(shot) ? '1' : '0';
			if (RED.includes(shot)) disc.style.scale = '3.8';
			on.ink(RED.includes(shot) ? '#fff6f3' : '#242022');
			const [wide, high] = on.room();
			const words = make('p', '');
			const set = () => texts.map((t) => {
				const span = make('span', t);
				words.append(span, ' ');
				return span;
			});
			const all = texts.join(' ');

			if (shot === 'jam' || shot === 'orbit') {
				const side = `${Math.min(wide, high * 1.1)}px`;
				Object.assign(next.style, { width: side, height: side });
				const face = draw('svg', { viewBox: '0 0 100 100', class: 'kx-p-round' }, next);
				// The line round the circle, as often as it takes to go once round.
				const times = Math.max(1, Math.round(44 / (all.length + 3)));
				const round = along(face, 'M50 7a43 43 0 1 1-.1 0', Array.from({ length: times }, () => [...texts, '·']).flat(), 268, 7);
				if (shot === 'orbit') {
					next.appendChild(make('div', '', 'kx-p-print'));
					spans = round.slice(0, texts.length);
				} else {
					next.append(make('i', '', 'kx-p-hand'), make('i', '', 'kx-p-hand kx-p-hand-short'), words);
					spans = set();
					inside(words, [parseFloat(side) * 0.64, parseFloat(side) * 0.4]);
				}
			} else if (shot === 'ombak') {
				const wave = draw('svg', { viewBox: '0 0 100 60', class: 'kx-p-wave' }, next);
				wave.style.width = `${Math.min(wide * 0.94, high * 1.5)}px`;
				const rows = [13, 32, 51].map((y) => along(wave, `M2 ${y + 4}Q26 ${y - 7} 50 ${y}T98 ${y - 3}`, texts, 96, 13));
				rows[0].concat(rows[2]).forEach((w) => w.setAttribute('class', 'kx-p-echo'));
				spans = rows[1];
			} else if (shot === 'sebar') {
				spans = texts.map((t, k) => {
					const word = words.appendChild(make('span', ''));
					word.append(...[...t].map((c, j) => {
						const letter = make('b', c);
						letter.style.rotate = `${((k + j) * 47) % 29 - 14}deg`;
						letter.style.translate = `0 ${(((k + j) * 31) % 7 - 3) * 0.05}em`;
						return letter;
					}));
					return word;
				});
				next.appendChild(words);
				beside(next, row);
				inside(words, [wide * 0.8, high * 0.8]);
			} else {
				spans = set();
				spans[key(texts)].classList.add('kx-p-key');
				next.appendChild(words);
				if (shot === 'puncak') {
					lockup(words, spans as HTMLElement[], key(texts, room.tl.timed ? room.tl.rows[row] : undefined), wide * 0.86, high);
					inside(words, [wide * 0.92, high * 0.9]);
				}
				else if (shot === 'jalan') {
					inside(words, [wide * 0.82, high * 0.72]);
					beside(next, row);
				}
				else {
					inside(words, [wide * (shot === 'satu' ? 0.9 : 0.66), high * (shot === 'satu' ? 0.8 : 0.6)]);
					if (shot === 'lingkar') {
						const loop = draw('svg', { viewBox: '0 0 200 100', class: 'kx-p-loop' }, next);
						draw('path', { d: 'M22 30C60-4 170 2 190 42C204 80 130 98 78 94C26 90-2 70 8 48C18 24 70 6 132 12', pathLength: '1' }, loop);
						draw('circle', { cx: '168', cy: '18', r: '3.4' }, loop);
						beside(next, row);
					}
				}
			}
			come();
			return spans as unknown as HTMLElement[];
		},
		lit(el, k) {
			// The last word of a line is marked, and that mark is where the next colour grows from.
			if (k !== spans.length - 1 || !(el instanceof HTMLElement) || !line || RED.includes(shot!)) return;
			const [to, from] = [el.getBoundingClientRect(), on.field.getBoundingClientRect()];
			// The field may be shot at an angle: only its own width says how big a screen px is.
			const k2 = on.field.offsetWidth / Math.max(1, from.width);
			// Put in place unseen, then grown: it does not travel there.
			disc.style.transition = 'none';
			disc.style.scale = '0';
			disc.style.translate = `${(to.x + to.width / 2 - from.x - from.width / 2) * k2}px ${(to.y + to.height / 2 - from.y - from.height / 2) * k2}px`;
			void disc.offsetWidth;
			disc.style.transition = '';
			disc.style.opacity = '1';
			disc.style.scale = String((to.width * k2 * 1.3) / Math.max(1, disc.offsetWidth));
			el.setAttribute('data-mark', '');
		}
	});
}
