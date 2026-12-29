// Coloured paper strips on a white dotted sheet, each sliding in with its words, and a flat colour
// wiping across between one line and the next.
import { OUT, fit, lean, make, spring, type Room, type Scene, arrive, leaveAside } from './common.ts';

/** About how many letters one strip holds. */
const WIDE = 9;

export function strip({ host, tl, light, calm }: Room): Scene {
	const sheet = host.appendChild(make('div', '', 'kx-dots'));
	const wipe = host.appendChild(make('i', '', 'kx-wipe'));
	let stack: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				const turned = row >= 0;
				row = w.row;
				if (stack) leaveAside(stack, calm || light);
				stack?.remove();
				stack = sheet.appendChild(make('div', '', 'kx-stack'));
				lean(stack, row);
				spans = [];
				let band: HTMLElement | undefined;
				let held = 0;
				// About five strips at most: a long line set a word to a strip stood as a tower.
				const wide = Math.max(WIDE, Math.ceil(tl.rows[row].reduce((n, x) => n + x.text.length + 1, 0) / 4));
				for (const x of tl.rows[row]) {
					if (!band || held + x.text.length > wide) {
						band = stack.appendChild(make('p', '', `kx-band kx-band-${(stack.children.length + row) % 4}`));
						held = 0;
					}
					held += x.text.length + 1;
					spans.push(make('span', x.text));
					band.append(spans[spans.length - 1], ' ');
				}
				for (const el of stack.children as Iterable<HTMLElement>) {
					fit(el, host, 0.7);
					// A wide band at full slant would ride over its neighbour.
					if (el.offsetWidth > host.clientWidth * 0.5) el.style.rotate = `${stack.children.length % 2 ? 0.5 : -0.5}deg`;
				}
				const over = stack.offsetHeight / (host.clientHeight * 0.72);
				if (over > 1) stack.style.fontSize = `${parseFloat(getComputedStyle(stack).fontSize) / over}px`;
				if (turned && !calm && !light) {
					arrive(stack, calm);
					wipe.style.background = ['#f5b800', '#0c0c0c', '#e8324a'][row % 3];
					wipe.animate([{ translate: '-101% 0' }, { translate: '0 0', offset: 0.45 }, { translate: '101% 0' }], {
						duration: 440,
						easing: 'cubic-bezier(.7,0,.3,1)'
					});
				}
			}
			const upto = i < 0 ? 0 : w.n + 1;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				const band = el.parentElement!;
				const first = !band.classList.contains('kx-on');
				el.classList.add('kx-hit');
				band.classList.add('kx-on');
				if (calm) return;
				const side = [...band.parentElement!.children].indexOf(band) % 2 ? 1 : -1;
				if (first) band.animate([{ opacity: 0, translate: `${side * 60}cqw 0`, filter: 'blur(0.12em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 560, easing: spring() });
				else el.animate([{ opacity: 0, scale: 1.25, filter: 'blur(0.1em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 300, delay: tl.timed ? 0 : k * 60, easing: OUT, fill: 'backwards' });
			});
			return i >= 0 ? spans[w.n] : undefined;
		},
		frame() {}
	};
}
