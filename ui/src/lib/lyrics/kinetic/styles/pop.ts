import { drawOut } from '../core.ts';
import { OUT, spring, make, fit, step, DRAWN, hold, type Room, type Scene } from './common.ts';

/** One word filling the stage, or the line set as a poster: a phrase to a row, each its own size. */
export function pop({ host, tl, light, calm }: Room): Scene {
	let box: HTMLElement | undefined;
	let row = -1;
	let pile: HTMLElement[] = [];
	let shown = -1;
	let said: HTMLElement | undefined;
	let drawn: { el: HTMLElement; text: string; secs: number } | undefined;
	// A quick word lands without a bounce; a longer one takes its time.
	const enter = (el: Element, from: Keyframe, delay: number, lasts: number) =>
		el.animate(calm ? [{ opacity: 0 }, {}] : [{ ...from, filter: 'blur(0.12em)' }, { opacity: 1, transform: 'none', filter: 'blur(0)' }], {
			duration: Math.max(220, Math.min(720, lasts * 1.2)),
			delay,
			easing: calm || lasts < 260 ? OUT : spring(),
			fill: 'both'
		});
	const leave = (el: Element, to: Keyframe) =>
		el.animate([{ filter: 'blur(0)' }, calm ? { opacity: 0, filter: 'blur(0.1em)' } : { ...to, filter: 'blur(0.1em)' }], { duration: 260, easing: OUT, fill: 'forwards' })
			.finished.then(() => el.remove(), () => {});
	return {
		show(i) {
			if (i < 0) return;
			if (i === shown) return said;
			shown = i;
			const w = tl.words[i];
			const kind = (['pile', 'letters', 'solid', 'slide', 'strip'] as const)[w.row % 5];
			const stacked = kind === 'pile' || kind === 'strip';
			if (w.row !== row) {
				row = w.row;
				if (box) leave(box, { opacity: 0, transform: 'translateX(-60cqw)' });
				box = make('div', '', stacked ? (kind === 'strip' ? 'kx-pile kx-strips' : 'kx-pile') : `kx-mid kx-${kind}`);
				host.append(box);
				// The whole line is laid out at once, unseen, so no word ever jumps to make room.
				pile = [];
				if (stacked) {
					let phrase: HTMLElement | undefined;
					let length = 0;
					// About five rows whatever the line: eight letters to a row made a tower of a long one.
					const room = Math.max(8, Math.ceil(tl.rows[row].reduce((n, x) => n + x.text.length + 1, 0) / 5));
					for (const x of tl.rows[row]) {
						if (!phrase || length + x.text.length > room) {
							phrase = box.appendChild(make('div', '', 'kx-phrase'));
							length = 0;
						}
						length += x.text.length + 1;
						pile.push(make('span', x.text));
						phrase.append(pile[pile.length - 1], ' ');
					}
					box.style.setProperty('--rows', String(box.children.length));
					for (const line of box.children) fit(line as HTMLElement, host, 0.66);
				}
			}
			const n = i - tl.rows[row][0].n - tl.words.findIndex((x) => x.row === row);
			if (stacked) {
				// A jump into the middle of a line shows what was already sung.
				pile.forEach((el, k) => (el.style.opacity = k < n ? '1' : ''));
				// A strip is laid down with its first word, not before.
				for (const line of box!.children) line.classList.remove('kx-on');
				for (const el of pile.slice(0, n + 1)) el.parentElement!.classList.add('kx-on');
				const el = (said = pile[n]);
				const a = el.getBoundingClientRect();
				const c = host.getBoundingClientRect();
				const dx = c.left + c.width / 2 - (a.left + a.width / 2);
				enter(el, { opacity: 0, transform: light ? 'translateX(.4em)' : `translate(${dx}px,0) scale(2.1)` }, n ? 40 : 0, w.end - w.start);
				if (light || calm || kind === 'strip') return el;
				// The words already down give way to the one landing, the nearest the most.
				for (const other of pile.slice(0, n)) {
					const ox = other.offsetLeft + other.offsetWidth / 2 - (el.offsetLeft + el.offsetWidth / 2);
					const push = 0.14 * Math.max(0, 1 - Math.hypot(ox, other.offsetTop - el.offsetTop) / (el.offsetHeight * 4));
					if (push)
						other.animate(
							[{ translate: '0 0' }, { translate: `${Math.sign(ox) * push}em 0`, offset: 0.35 }, { translate: '0 0' }],
							{ duration: 520, delay: 190, easing: OUT }
						);
				}
				return el;
			}
			for (const old of box!.children)
				leave(old, kind === 'letters'
					? { opacity: 0, transform: 'translateX(-38cqw) rotate(-4deg)' }
					: kind === 'solid'
					? { opacity: 0, transform: 'translateX(-38cqw) scale(1.35)' }
					: { opacity: 0, transform: 'translateX(38cqw) skewX(12deg)' });
			const el = (said = make('span', ''));
			if (kind === 'letters') {
				// The word bent along an arc, its letters flying in one after another, one in the accent.
				const text = w.held ? drawOut(w.text, DRAWN) : w.text;
				const chars = [...text].map((c) => el.appendChild(make('span', c, 'kx-ch')));
				chars[(w.n * 3 + 1) % chars.length].classList.add('kx-odd');
				box!.append(el);
				fit(el, host, 0.64);
				const step = Math.min(55, ((w.end - w.start) * 0.5) / chars.length);
				chars.forEach((c, k) => {
					const u = chars.length > 1 ? k / (chars.length - 1) - 0.5 : 0;
					c.style.translate = `0 ${u * u * 0.6}em`;
					c.style.rotate = `${u * 16}deg`;
					enter(c, { opacity: 0, transform: `translate(${u * -1.6}em,0) rotate(${u * -110}deg) scale(1.7)` }, k * step, w.end - w.start);
				});
				drawn = undefined;
				return el;
			}
			const tall = el.appendChild(make('span', w.held ? drawOut(w.text, DRAWN) : w.text, 'kx-tall'));
			box!.append(el);
			fit(el, host, 0.64);
			// The poster word is stretched to the height of the stage, as far as it stays readable.
			if (kind === 'solid') tall.style.transform = `scaleY(${Math.max(1, Math.min(1.9, (host.clientHeight * 0.62) / el.offsetHeight))})`;
			tall.textContent = w.text;
			drawn = w.held && !calm ? { el: tall, text: w.text, secs: 0 } : undefined;
			enter(el, kind === 'solid'
				? { opacity: 0, transform: `translateX(${w.n % 2 ? 22 : -22}cqw) scale(.55) rotate(${w.n % 2 ? 7 : -7}deg)` }
				: { opacity: 0, transform: 'translateX(-40cqw) skewX(-20deg)' }, 90, w.end - w.start);
			return el;
		},
		frame(dt) {
			if (drawn) hold(drawn.el, drawn.text, (drawn.secs += dt));
		}
	};
}
