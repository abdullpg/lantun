// Denyut / Pulse (`../css/denyut.css`): perbaikan logika highlight belakang teks + lookahead
// baris berikutnya sehingga cakram transisi merah hanya muncul bila baris berikutnya benar-benar
// menuju shot merah dalam section yang sama, dengan ukuran pil proporsional & rapi.
import { sectionsOf, shotOf, type Shot } from '../core.ts';
import { make, type Room, type Scene } from './common.ts';
import { inside, key, lockup, sheet, sung, turn } from './posters.ts';

const NS = 'http://www.w3.org/2000/svg';
const draw = <K extends keyof SVGElementTagNameMap>(tag: K, set: Record<string, string>, into?: Element) => {
	const el = document.createElementNS(NS, tag);
	for (const [name, value] of Object.entries(set)) el.setAttribute(name, value);
	into?.append(el);
	return el;
};
let paths = 0;
function along(svg: SVGElement, d: string, texts: string[], length: number, size: number) {
	const id = `kx-p-path-${paths++}`;
	draw('path', { id, d, fill: 'none' }, svg);
	const text = draw('text', { 'font-size': String(Math.min(size, length / Math.max(1, texts.join(' ').length * 0.66))) }, svg);
	const path = draw('textPath', { href: `#${id}`, textLength: String(length), lengthAdjust: 'spacingAndGlyphs' }, text);
	return texts.map((t) => {
		const word = draw('tspan', {}, path);
		word.textContent = `${t} `;
		return word;
	});
}
const RED: readonly Shot[] = ['jalan', 'jam'];

export function denyut(room: Room): Scene {
	const on = sheet(room, 'denyut');
	const disc = on.field.appendChild(make('i', '', 'kx-p-disc'));
	let line: HTMLElement | undefined;
	let shot: Shot | undefined;
	let nextIsRed = false;
	let spans: Element[] = [];
	const parts = sectionsOf(room.tl);

	const textsOfRow = (r: number) =>
		room.tl.timed ? room.tl.rows[r].map((x) => x.text.trim()) : room.tl.rows[r][0].text.trim().split(/\s+/);

	return sung(room, {
		build(texts, row) {
			const prevShot = shot;
			shot = shotOf(texts, row + (room.lap ?? 0), prevShot);

			// Lookahead: cek apakah baris berikutnya (di section yang sama) akan memakai shot merah.
			nextIsRed = false;
			if (row + 1 < room.tl.rows.length && parts[row + 1] === parts[row]) {
				const upcoming = shotOf(textsOfRow(row + 1), row + 1 + (room.lap ?? 0), shot);
				nextIsRed = RED.includes(upcoming);
			}

			const isRed = RED.includes(shot);
			const repaint = on.field.hasAttribute('data-red') !== isRed;
			const hadMark = !!line?.querySelector('[data-mark]');
			const { next, come } = turn(room, on.field, line, row, repaint || hadMark);
			line = next;
			if (repaint && !room.calm)
				next.animate(
					[
						{ opacity: 0, filter: 'blur(0.06em)' },
						{ opacity: 1, filter: 'blur(0)' }
					],
					{ duration: 150, delay: isRed ? 160 : 50, fill: 'backwards' }
				);
			next.dataset.shot = shot;
			on.field.toggleAttribute('data-red', isRed);
			disc.style.opacity = isRed ? '1' : '0';
			if (isRed) {
				disc.style.borderRadius = '50%';
				disc.style.scale = '3.8';
			} else {
				disc.style.scale = '0';
			}
			on.ink(isRed ? '#fff6f3' : '#242022');
			const [wide, high] = on.room();
			const words = make('p', '');
			const set = () =>
				texts.map((t) => {
					const span = make('span', t);
					words.append(span, ' ');
					return span;
				});
			const all = texts.join(' ');

			if (shot === 'jam' || shot === 'orbit') {
				const side = `${Math.min(wide, high * 1.1)}px`;
				Object.assign(next.style, { width: side, height: side });
				const face = draw('svg', { viewBox: '0 0 100 100', class: 'kx-p-round' }, next);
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
					word.append(
						...[...t].map((c, j) => {
							const letter = make('b', c);
							letter.style.rotate = `${((k + j) * 47) % 11 - 5}deg`;
							letter.style.translate = `0 ${(((k + j) * 31) % 5 - 2) * 0.02}em`;
							return letter;
						})
					);
					if (k < texts.length - 1) words.append(' ');
					return word;
				});
				next.appendChild(words);
				inside(words, [wide * 0.8, high * 0.8]);
			} else {
				spans = set();
				spans[key(texts)].classList.add('kx-p-key');
				next.appendChild(words);
				if (shot === 'puncak') {
					lockup(words, spans as HTMLElement[], key(texts, room.tl.timed ? room.tl.rows[row] : undefined), wide * 0.86, high);
					inside(words, [wide * 0.92, high * 0.9]);
				} else if (shot === 'jalan') {
					inside(words, [wide * 0.82, high * 0.72]);
				} else {
					inside(words, [wide * (shot === 'satu' ? 0.9 : 0.66), high * (shot === 'satu' ? 0.8 : 0.6)]);
					if (shot === 'lingkar') {
						const loop = draw('svg', { viewBox: '0 0 200 100', class: 'kx-p-loop' }, next);
						const sungBy = room.tl.rows[row];
						draw(
							'path',
							{
								d: 'M22 30C60-4 170 2 190 42C204 80 130 98 78 94C26 90-2 70 8 48C18 24 70 6 132 12',
								pathLength: '1',
								style: `animation-delay:${sungBy[sungBy.length - 1].start - sungBy[0].start + 150}ms`
							},
							loop
						);
						draw('circle', { cx: '168', cy: '18', r: '3.4' }, loop);
					}
				}
			}
			come();
			return spans as unknown as HTMLElement[];
		},
		lit(el, k) {
			// Highlight pil transisi hanya muncul jika baris berikutnya benar-benar shot merah.
			if (!nextIsRed || k !== spans.length - 1 || !(el instanceof HTMLElement) || !line || RED.includes(shot!)) return;
			if ((el.textContent?.trim().length ?? 0) < 3) return;
			const redKey = shot === 'lingkar' || shot === 'satu' ? line.querySelector('.kx-p-key') : null;
			if (redKey && redKey !== el) return;

			const letters = document.createRange();
			letters.selectNodeContents(el);
			const to = letters.getBoundingClientRect();
			const from = on.field.getBoundingClientRect();
			if (!to.width || !to.height || !from.width) return;

			const k2 = on.field.offsetWidth / Math.max(1, from.width);
			const cx = (to.x + to.width / 2 - from.x - from.width / 2) * k2;
			const cy = (to.y + to.height / 2 - from.y - from.height / 2) * k2;
			const across = Math.max(1, disc.offsetWidth);
			// Ukuran pas (sedikit bantalan) agar tidak menelan kata baris lain.
			const sx = Math.min(0.65, (to.width * k2 * 1.14) / across);
			const sy = Math.min(0.24, (to.height * k2 * 1.18) / across);

			disc.style.transition = 'none';
			disc.style.borderRadius = '999px';
			disc.style.scale = '0';
			disc.style.translate = `${cx.toFixed(1)}px ${cy.toFixed(1)}px`;
			void disc.offsetWidth;
			disc.style.transition = '';
			disc.style.opacity = '1';
			disc.style.scale = `${sx.toFixed(3)} ${sy.toFixed(3)}`;
			el.setAttribute('data-mark', '');
		}
	});
}