import { Spring, paced, type Word } from '../core.ts';
import { OUT, make, step, type Room, type Scene } from './common.ts';

/** The line set into a page of the song's other lines, the camera moving to it. */
export function page({ host, tl, light, calm }: Room): Scene {
	let sheet: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	const cam = { x: new Spring(0, 130, 23), y: new Spring(0, 130, 23), s: new Spring(1, 110, 21) };
	const said = tl.rows.map((r) => r.map((w) => w.text).join(' '));
	const build = (line: Word[]) => {
		const at = line[0].row;
		// Other lines of this song stand in for prose: always in the reader's language, and it
		// changes with every page.
		const prose = (from: number, n: number) =>
			Array.from({ length: n }, (_, k) => said[(at + from + k * 3) % said.length]).join('. ') + '.';
		const next = make('div', '', 'kx-page');
		for (let n = 0; n < 5 + (at % 4); n++) next.append(make('p', prose(n * 2 + 1, 4), n % 3 === 1 ? 'kx-lean' : ''));
		const p = make('p', prose(1, 1 + (at % 2)) + ' ');
		// A line timed as a whole is marked a word after a word.
		const texts = tl.timed ? line.map((w) => w.text) : line[0].text.split(/\s+/);
		const words = texts.map((t) => make('span', `${t} `));
		// The marked line is a sentence of its own, not run into the next.
		const last = texts[texts.length - 1];
		if (!/[.,!?…;:]$/.test(last)) words[words.length - 1].textContent = last;
		p.append(...words, /[.,!?…;:]$/.test(last) ? '' : '. ', prose(2, 3));
		next.append(p);
		for (let n = 0; n < 7; n++) next.append(make('p', prose(n * 2 + 4, 4), n % 4 === 2 ? 'kx-lean' : ''));
		return [next, words] as const;
	};
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			const fresh = w.row !== row;
			if (fresh) {
				const old = sheet;
				old?.animate([{ opacity: 1 }, { opacity: 0, translate: '-18cqw -30cqh', filter: light || calm ? 'none' : 'blur(9px)' }],
					{ duration: 260, easing: OUT, fill: 'forwards' }).finished.then(() => old.remove(), () => {});
				[sheet, spans] = build(tl.rows[w.row]);
				row = w.row;
				host.append(sheet);
				if (old)
					sheet.animate([{ opacity: 0, filter: light || calm ? 'none' : 'blur(9px)' }, { opacity: 1 }],
						{ duration: 320, delay: 90, easing: OUT, fill: 'backwards' });
			}
			// A page just put down is styled once unmarked, or the mark is there at once, not drawn.
			if (fresh) void sheet!.offsetWidth;
			spans.forEach((el, k) => {
				if (!tl.timed && !calm) el.style.transitionDelay = `${k * paced(spans.length, w.end - w.start)}ms`;
				el.classList.toggle('kx-hit', i >= 0 && (!tl.timed || k <= w.n));
			});
			const el = spans[tl.timed ? w.n : 0];
			// The middle of what is being sung: a whole line may run over several rows.
			const end = tl.timed ? el : spans[spans.length - 1];
			const x = sheet!.offsetWidth <= host.clientWidth ? 0 : host.clientWidth / 2 - el.offsetLeft - el.offsetWidth / 2;
			const y = host.clientHeight / 2 - (el.offsetTop + end.offsetTop + end.offsetHeight) / 2;
			if (fresh) [cam.x.x, cam.y.x, cam.s.x] = [x && x + host.clientWidth * 0.22, y + host.clientHeight * 0.35, 0.9];
			cam.x.aim(x);
			cam.y.aim(y);
			cam.s.aim(1);
			// The zoom turns about the line, not the page's corner.
			sheet!.style.transformOrigin = `${spans[0].offsetLeft}px ${spans[0].offsetTop}px`;
		},
		frame(dt) {
			if (sheet) sheet.style.transform = `translate(${step(cam.x, dt, calm)}px,${step(cam.y, dt, calm)}px) scale(${step(cam.s, dt, calm)})`;
		}
	};
}
