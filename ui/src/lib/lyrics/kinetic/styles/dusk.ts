import { OUT, make, type Room, type Scene } from './common.ts';

/** A page at dusk: each line set tight as one piece, its longest word large, the small words tucked
 *  against it and the last written in a fine script. Every third line is justified instead. */
export function dusk({ host, tl, light, calm }: Room): Scene {
	let block: HTMLElement | undefined;
	let row = -1;
	/** One span to a word of the line, in the order they are sung. */
	let spans: HTMLElement[] = [];
	const build = (r: number) => {
		const words = tl.rows[r];
		const texts = tl.timed ? words.map((w) => w.text) : words[0].text.split(/\s+/);
		spans = texts.map((text, k) => {
			const el = make('span', text);
			// A whole line arrives in one sweep; timed words each take their own time.
			const lasts = tl.timed ? words[k].end - words[k].start : 500;
			el.style.transitionDuration = `${calm ? 0 : Math.max(120, Math.min(700, lasts))}ms`;
			el.style.transitionDelay = tl.timed || calm ? '0ms' : `${k * 70}ms`;
			return el;
		});
		const next = make('div', '', texts.length > 8 ? 'kx-dusk kx-wordy' : 'kx-dusk');
		const part = (cls: string, from: number, to: number) => {
			if (to <= from) return;
			// The longest word of a group is set up a size: no two neighbours quite the same.
			if (to - from > 1)
				spans.slice(from, to).reduce((a, b) => (b.textContent!.length > a.textContent!.length ? b : a)).classList.add('kx-up');
			const p = next.appendChild(make('p', '', cls));
			p.append(...spans.slice(from, to).flatMap((el) => [el, ' ']));
		};
		if (r % 3 === 2 && texts.length > 3) {
			next.classList.add('kx-just');
			part('kx-even', 0, texts.length);
		} else {
			const long = (k: number) => texts[k].length + (tl.timed && words[k].held ? 6 : 0);
			const hero = texts.reduce((best, _, k) => (long(k) > long(best) ? k : best), 0);
			const script = texts.length - 1 - hero >= 2 ? texts.length - 1 : texts.length;
			part('kx-lead', 0, hero);
			part(texts[hero].length < 5 ? 'kx-hero kx-short' : 'kx-hero', hero, hero + 1);
			part('kx-tail', hero + 1, script);
			part('kx-script', script, texts.length);
		}
		return next;
	};
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				const old = block;
				old?.animate([{ opacity: 1 }, { opacity: 0, scale: 1.08, filter: light || calm ? 'none' : 'blur(8px)' }],
					{ duration: 280, easing: OUT, fill: 'forwards' }).finished.then(() => old.remove(), () => {});
				row = w.row;
				block = host.appendChild(build(row));
				const widest = Math.max(block.offsetWidth, ...spans.map((el) => el.offsetWidth));
				const over = Math.max(widest / (host.clientWidth * 0.8), block.offsetHeight / (host.clientHeight * 0.8));
				if (over > 1) block.style.fontSize = `${parseFloat(getComputedStyle(block).fontSize) / over}px`;
				// Its words must be seen out of place once, to have somewhere to come from.
				void block.offsetWidth;
			}
			spans.forEach((el, k) => el.classList.toggle('kx-hit', i >= 0 && (!tl.timed || k <= w.n)));
			return i >= 0 ? spans[tl.timed ? w.n : 0] : undefined;
		},
		frame() {}
	};
}
