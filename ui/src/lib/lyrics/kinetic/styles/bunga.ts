// After the reference (baaaronnnn), kept restrained: one real flower spray photographed on black
// (CC0, `static/bunga`) large to one side, light burning in from the upper left, and a few fine
// words of serif. No stickers, no spokes.
import { sectionsOf } from '../core.ts';
import { OUT, fit, lean, make, type Room, type Scene } from './common.ts';

export function bunga({ host, tl, light, calm }: Room): Scene {
	const garden = host.appendChild(make('div', '', 'kx-garden'));
	for (const [name, cls] of [['anggrek', 'kx-spray'], ['aster', 'kx-near']]) {
		const img = garden.appendChild(document.createElement('img'));
		img.alt = '';
		img.src = `/bunga/${name}.webp`;
		img.className = cls;
	}
	// Petals torn loose: pieces of the same photograph, carried across.
	for (let k = 0; k < 6; k++) garden.appendChild(make('i', '', 'kx-petal')).style.cssText = `--n:${k};top:${8 + ((k * 37) % 70)}cqh`;
	garden.appendChild(make('i', '', 'kx-bloomlight'));
	const flash = garden.appendChild(make('i', '', 'kx-white'));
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
					part = next;
					garden.dataset.take = String(part % 4);
					// A new section opens burnt out white, and the picture comes through.
					if (!calm && !light) flash.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 1100, easing: OUT });
				}
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				const first = Math.ceil(texts.length * 0.62);
				spans = texts.map((text) => make('span', text));
				const old = block;
				old?.animate([{}, { opacity: 0, filter: calm || light ? 'none' : 'blur(1.4cqh)' }], { duration: 420, easing: OUT, fill: 'forwards' }).finished.then(
					() => old.remove(),
					() => {}
				);
				block = make('div', '', `kx-verse kx-verse-${row % 2}`);
				lean(block, row);
				block.appendChild(make('p', '', 'kx-serif')).append(...spans.slice(0, first).flatMap((el) => [el, ' ']));
				if (first < spans.length) block.appendChild(make('p', '', 'kx-after')).append(...spans.slice(first).flatMap((el) => [el, ' ']));
				garden.insertBefore(block, flash);
				fit(block, host, 0.6);
				// Set low in some takes: a long line is made smaller rather than run off the bottom.
				const tall = block.offsetHeight / Math.max(1, host.clientHeight * 0.92 - block.offsetTop);
				if (tall > 1) block.style.fontSize = `${parseFloat(getComputedStyle(block).fontSize) / Math.sqrt(tall)}px`;
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm)
					el.animate([{ opacity: 0, filter: 'blur(0.3em) brightness(2)' }, { opacity: 1, filter: 'blur(0) brightness(1)' }], {
						duration: 620,
						delay: tl.timed ? 0 : k * 80,
						easing: OUT,
						fill: 'backwards'
					});
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame() {}
	};
}
