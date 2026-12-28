// Hand lettering thrown in among flat shapes, on white or on deep violet by the section, and a star
// opening over the picture when it changes.
import { sectionsOf } from '../core.ts';
import { OUT, fit, lean, make, spring, type Room, type Scene } from './common.ts';

/** Kind, left %, top %, size in cqh: two large ones cut by the frame on opposite corners and two
 *  small accents, so they compose the picture instead of scattering round the words. */
const SHAPES = [['orb', 76, -30, 92], ['ring', -12, 54, 76], ['square', 10, 14, 12], ['star', 87, 75, 11]] as const;

export function bentuk({ host, tl, light, calm }: Room): Scene {
	const room = host.appendChild(make('div', '', 'kx-shapes'));
	for (const [kind, x, y, size] of SHAPES) {
		room.appendChild(make('i', '', `kx-shape kx-${kind}`)).style.cssText = `--x:${x}%;--y:${y}%;--s:${size}cqh`;
	}
	const star = room.appendChild(make('i', '', 'kx-iris'));
	let block: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	let part = -1;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				const next = sectionsOf(tl)[row];
				if (next !== part) {
					if (part >= 0 && !calm && !light)
						star.animate([{ scale: 0, rotate: '-90deg', opacity: 1 }, { scale: 14, rotate: '40deg', opacity: 1, offset: 0.75 }, { scale: 16, opacity: 0 }], {
							duration: 760,
							easing: 'cubic-bezier(.6,0,.3,1)'
						});
					part = next;
					// The other side of the picture for the next section, under the opening star.
					room.toggleAttribute('data-flip', part % 2 === 1);
				}
				const old = block;
				old?.animate([{}, { opacity: 0, scale: 1.5, filter: calm || light ? 'none' : 'blur(1.4cqh)' }], { duration: 280, easing: 'cubic-bezier(.5,0,1,.6)', fill: 'forwards' })
					.finished.then(() => old.remove(), () => {});
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				block = room.insertBefore(make('div', '', 'kx-letters-fly'), star);
				lean(block, row);
				// The longest word is the loud one, so "the" is never shouted.
				const loud = texts.reduce((best, t, k) => (t.length > texts[best].length ? k : best), 0);
				spans = texts.map((text, k) => make('span', text, k === loud ? 'kx-loud' : ''));
				block.append(...spans.flatMap((el) => [el, ' ']));
				fit(block, host, 0.76);
				const tall = block.offsetHeight / (host.clientHeight * 0.68);
				if (tall > 1) block.style.fontSize = `${parseFloat(getComputedStyle(block).fontSize) / Math.sqrt(tall)}px`;
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				const side = k % 2 ? 1 : -1;
				if (!calm)
					el.animate(
						[{ opacity: 0, translate: `${side * 22}cqw ${(k % 3) * 8 - 8}cqh`, rotate: `${side * 40}deg`, filter: 'blur(0.16em)' }, { opacity: 1, filter: 'blur(0)' }],
						{ duration: 520, delay: tl.timed ? 0 : k * 80, easing: k % 2 ? spring() : OUT, fill: 'backwards' }
					);
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame() {}
	};
}
