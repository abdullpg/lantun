import { Spring, stressed, writing } from '../core.ts';
import { make, step, stroke, type Room, type Scene } from './common.ts';

/** The song written out by hand on ruled paper, each word as it is sung. */
export function handwriting({ host, tl, calm }: Room): Scene {
	const note = make('div', '', 'kx-note');
	const spans: HTMLElement[] = [];
	const marked = stressed(tl);
	for (const row of tl.rows) {
		const p = make('p', '');
		for (const w of row) {
			const el = make('span', tl.timed ? w.text : '', 'kx-ink');
			// A line timed as a whole is still written a word after a word.
			if (!tl.timed) el.append(...w.text.split(/\s+/).flatMap((t) => [make('bdi', t), ' ']));
			// A hand never sets two words quite alike.
			const lean = ((spans.length * 7) % 5) - 2;
			el.style.rotate = `${lean * 0.5}deg`;
			el.style.translate = `0 ${((spans.length * 3) % 3) - 1}px`;
			// The pen goes back over a word only where the song leans on it: circled in the chorus.
			if (marked.has(w)) el.append(stroke(tl.chorus.has(w.row)));
			spans.push(el);
			p.append(el, ' ');
		}
		note.append(p);
	}
	host.append(note);
	const scroll = new Spring(0, 70, 17);
	let written = -1;
	let first = true;
	let pen: Animation[] = [];
	return {
		show(i) {
			if (written !== i) pen.forEach((a) => a.cancel());
			spans.forEach((el, k) => el.classList.toggle('kx-hit', k <= i));
			const at = Math.max(0, i);
			const el = spans[at];
			// The line being sung leads: the one before stands back, older ones leave the sheet before
			// they reach its top edge and are cut there.
			const now = tl.words[at].row;
			[...note.children].forEach((p, n) => {
				p.classList.toggle('kx-past', n === now - 1);
				p.classList.toggle('kx-gone', n < now - 1);
			});
			// The pen crosses the word in the time it is sung. A word already there stays as it is.
			if (i >= 0 && i !== written && !calm) {
				const parts = tl.timed ? [el] : [...el.querySelectorAll('bdi')];
				const texts = parts.map((p) => p.textContent!);
				pen = parts.map((part, k) => {
					const at = writing(texts, k, tl.words[i].end - tl.words[i].start, tl.timed);
					return part.animate([{ clipPath: 'inset(-30% 100% -30% -5%)' }, { clipPath: 'inset(-30% -8% -30% -5%)' }],
						{ duration: at.lasts, delay: at.delay, fill: 'backwards', easing: 'cubic-bezier(.35,.1,.45,1)' });
				});
			}
			written = i;
			scroll.follow(host.clientHeight * 0.52 - (el.offsetTop + el.offsetHeight / 2), host.clientHeight * 0.7, 0.1, first);
			first = false;
		},
		frame(dt) {
			note.style.transform = `translateY(${step(scroll, dt, calm)}px)`;
		}
	};
}
