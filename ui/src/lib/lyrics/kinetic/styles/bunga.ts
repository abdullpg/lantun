import { sectionsOf } from '../core.ts';
import { OUT, fit, lean, make, type Room, type Scene, arrive, leaveAside } from './common.ts';

export function bunga({ host, tl, light, calm }: Room): Scene {
	const garden = host.appendChild(make('div', '', 'kx-garden'));
	const spray = garden.appendChild(document.createElement('img'));
	spray.alt = '';
	spray.src = '/bunga/anggrek.webp';
	spray.className = 'kx-spray';
	for (let k = 0; k < 6; k++)
		garden.appendChild(make('i', '', 'kx-petal')).style.cssText =
			`--n:${k};top:${8 + ((k * 37) % 70)}cqh;background-image:url('/bunga/kelopak-${(k % 3) + 1}.webp')`;
	garden.appendChild(make('i', '', 'kx-bloomlight'));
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
				}
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				const first = Math.ceil(texts.length * 0.62);
				spans = texts.map((text) => make('span', text));
				if (block) leaveAside(block, calm || light);
				block?.remove();
				block = make('div', '', `kx-verse kx-verse-${row % 2}`);
				lean(block, row);
				block.appendChild(make('p', '', 'kx-serif')).append(...spans.slice(0, first).flatMap((el) => [el, ' ']));
				if (first < spans.length) block.appendChild(make('p', '', 'kx-after')).append(...spans.slice(first).flatMap((el) => [el, ' ']));
				garden.appendChild(block);
				arrive(block, calm || light);
				fit(block, host, 0.38);
				const tall = block.offsetHeight / Math.max(1, host.clientHeight * 0.92 - block.offsetTop);
				if (tall > 1) block.style.fontSize = `${parseFloat(getComputedStyle(block).fontSize) / Math.sqrt(tall)}px`;
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm)
					el.animate([{ opacity: 0, filter: 'blur(0.24em) brightness(1.25)' }, { opacity: 1, filter: 'blur(0) brightness(1)' }], {
						duration: 580,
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