import { OUT, make, type Room, type Scene } from './common.ts';

/** Field and ink, line by line: the green and the white lead, the others drop in between, and no
 *  two lines running wear the same pair. */
const GREEN = ['#8ace00', '#0c0f02'] as const;
const WHITE = ['#f4f3ee', '#10100e'] as const;
const PAIRS = [
	GREEN,
	WHITE,
	['#ff5c9f', '#22000f'],
	GREEN,
	['#0c0c0c', '#8ace00'],
	WHITE,
	GREEN,
	['#2233ee', '#f2f3ff'],
	WHITE,
	['#ff5a14', '#1c0600'],
	GREEN,
	['#c8a6ff', '#190635'],
	WHITE,
	['#ffe11f', '#161300']
] as const;
/** How the next colour comes over the last: a sweep, a rise, an iris, a shutter. */
const WIPES = ['inset(0 100% 0 0)', 'inset(100% 0 0 0)', 'circle(0% at 50% 50%)', 'inset(50% 0 50% 0)'] as const;

/** One flat colour and the line in small squeezed lower case, both changing with every line. */
export function brat({ host, tl, calm }: Room): Scene {
	let field: HTMLElement | undefined;
	let row = -1;
	let spans: HTMLElement[] = [];
	const stage = host.closest<HTMLElement>('.kx-stage');
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				const old = field;
				const [back, ink] = PAIRS[row % PAIRS.length];
				const texts = tl.timed ? tl.rows[row].map((x) => x.text.trim()) : tl.rows[row][0].text.split(/\s+/);
				field = host.appendChild(make('div', '', 'kx-brat'));
				field.style.background = back;
				field.style.color = ink;
				// The translation under it is written in the same ink.
				stage?.style.setProperty('--kx-brat-ink', ink);
				const line = field.appendChild(make('p', ''));
				spans = texts.map((text) => make('span', text));
				line.append(...spans.flatMap((el) => [el, ' ']));
				// The words stay inside what is coloured: the whole stage, or only the card.
				const card = stage?.matches('[data-follow][data-auto]');
				const [wide, high] = card ? [field.clientWidth * 0.84, field.clientHeight * 0.76] : [host.clientWidth * 0.78, host.clientHeight * 0.62];
				for (let k = 0; k < 8; k++) {
					// `scrollWidth` also counts one long word that cannot wrap; 0.84 is the squeeze.
					const over = Math.max((line.scrollWidth * 0.84) / wide, line.offsetHeight / high);
					if (over <= 1) break;
					line.style.fontSize = `${parseFloat(getComputedStyle(line).fontSize) / Math.max(1.05, Math.sqrt(over))}px`;
				}
				const ms = calm || !old ? 0 : 420;
				field.animate([{ clipPath: WIPES[row % WIPES.length] }, { clipPath: row % 4 === 2 ? 'circle(100% at 50% 50%)' : 'inset(0 0 0 0)' }],
					{ duration: ms, easing: 'cubic-bezier(.75,0,.15,1)' }).finished.then(() => old?.remove(), () => old?.remove());
				line.animate([{ scale: '1.3 1.3', filter: 'blur(0.3em)' }, { scale: '1 1', filter: 'blur(0.028em)' }], { duration: ms, easing: OUT });
			}
			spans.forEach((el, k) => {
				const hit = i >= 0 && (!tl.timed || k <= w.n);
				if (hit && !el.classList.contains('kx-hit') && !calm)
					el.animate([{ scale: '1 1.3', translate: '0 -0.1em' }, { scale: '1 1', translate: '0 0' }], { duration: 260, easing: OUT });
				el.classList.toggle('kx-hit', hit);
			});
			return undefined;
		},
		frame() {}
	};
}
