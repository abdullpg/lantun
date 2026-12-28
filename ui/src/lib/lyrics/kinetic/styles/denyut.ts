// Denyut (`../css/denyut.css`): red and black on paper, and every line gets the shot its words ask
// for (`shotOf` in `../core.ts`), never the same one twice running.
import { shotOf, type Shot } from '../core.ts';
import { make, type Room, type Scene } from './common.ts';
import { inside, key, sheet, sung, thing, turn } from './posters.ts';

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
	on.field.appendChild(make('i', '', 'kx-p-disc'));
	let line: HTMLElement | undefined;
	let shot: Shot | undefined;
	let run: HTMLElement | undefined;
	let spans: Element[] = [];
	return sung(room, {
		build(texts, row) {
			const { next, come } = turn(room, on.field, line, row);
			line = next;
			shot = shotOf(texts, row, shot);
			// A line timed as a whole has no word to run along to.
			if (shot === 'jalan' && !room.tl.timed) shot = 'lingkar';
			next.dataset.shot = shot;
			on.field.toggleAttribute('data-red', RED.includes(shot));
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
				if (shot === 'jalan') {
					run = words;
					// No single word may be wider than the frame it is run through.
					const long = Math.max(...spans.map((s) => (s as HTMLElement).offsetWidth));
					if (long > wide * 0.9) words.style.fontSize = `${(parseFloat(getComputedStyle(words).fontSize) * wide * 0.9) / long}px`;
				} else {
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
			// The clock says one word at a time.
			if (shot === 'jam') spans[k - 1]?.setAttribute('data-past', '');
			if (shot !== 'jalan' || !run) return;
			// The camera runs along the line to the word being sung; what would be cut fades instead.
			const at = el.offsetLeft + el.offsetWidth / 2;
			run.style.translate = `${run.offsetLeft + run.offsetWidth / 2 - at}px 0`;
			const half = on.room()[0] * 0.58;
			for (const s of spans as HTMLElement[])
				s.toggleAttribute('data-far', s !== el && Math.abs(s.offsetLeft + s.offsetWidth / 2 - at) + s.offsetWidth / 2 > half);
		}
	});
}
