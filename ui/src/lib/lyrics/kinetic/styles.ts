// The kinetic styles. Each builds its own nodes inside the host (styled by KineticStage.svelte,
// `.kx-*`), is told which word is being sung, and moves what it must on every frame. Only
// `transform`, `opacity` and the odd `filter` change per frame: nothing is laid out again.
import { Spring, drawOut, screenOf, springFor, type Timeline, type Word } from './core.ts';

/** `show` answers with the word now being sung, where the style has one of its own to point at.
 *  `swell` is the beat: 1 at rest, a little over on a hit. */
export type Scene = { show(i: number): HTMLElement | void; frame(dt: number, t: number, swell: number): void };
export type Room = { host: HTMLElement; tl: Timeline; light: boolean; calm: boolean };

const SPRING = 'linear(0, .36 12%, .75 23%, .99 34%, 1.055 44%, 1.04 55%, 1.008 68%, .996 80%, 1)';
const OUT = 'cubic-bezier(.23,1,.32,1)';
const spring = () => (CSS.supports('animation-timing-function', SPRING) ? SPRING : 'cubic-bezier(.34,1.4,.64,1)');

const make = (tag: string, text: string, cls = '') => {
	const el = document.createElement(tag);
	el.textContent = text;
	el.className = cls;
	return el;
};
/** A word wider than its share of the stage is set smaller rather than cut at the edges. */
const fit = (el: HTMLElement, host: HTMLElement, share: number) => {
	const over = el.offsetWidth / (host.clientWidth * share);
	if (over > 1) el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) / over}px`;
};
/** Under reduced motion a spring is where it is going at once. */
const step = (s: Spring, dt: number, calm: boolean) => (calm ? (s.x = s.to) : s.step(dt));

/** A move timed to its word: a quick one snaps home, a normal one overshoots a touch, a long one
 *  swings in. */
const feel = (ms: number) => {
	const { k, c } = springFor(ms);
	return { k: k * 1.8, c: c * 1.3 };
};

/** How many times a held vowel is repeated at most, one more for every fifth of a second held. */
const DRAWN = 4;
const hold = (el: HTMLElement, text: string, secs: number) => {
	const now = drawOut(text, Math.max(0, Math.min(DRAWN, Math.floor((secs - 0.25) / 0.2))));
	if (el.textContent !== now) el.textContent = now;
};

/** A drum of words: the sung one fills the middle, the one just sung rolls up and away small, the
 *  one coming waits below. A turn smears, the way a fast move does on film. */
function reel({ host, tl, light, calm }: Room): Scene {
	type Item = { el: HTMLElement; d: number; age: number; y: Spring; s: Spring; a: Spring; r: Spring };
	// Height as a share of the stage, scale, opacity and lean of the word d places from the sung one.
	const AT: Record<number, [number, number, number, number]> = {
		[-2]: [-0.5, 0.16, 0, 60],
		[-1]: [-0.34, 0.28, 0.92, 38],
		0: [0, 1, 1, 0],
		1: [0.34, 0.28, 0.75, -38],
		2: [0.5, 0.16, 0, -60]
	};
	const live = new Map<number, Item>();
	let shown = -2;
	const born = (k: number, d: number): Item => {
		const w = tl.words[k];
		// A boxed word now and then: a held one, or the one opening every other line.
		const boxed = w.held || (w.n === 0 && w.row % 2 === 0) ? ' kx-boxed' : '';
		const el = make('div', w.text, `kx-word kx-reel kx-face-${Math.floor(w.row / 4) % 3}${boxed}`);
		host.append(el);
		// Sized for its longest form, so a drawn-out vowel never pushes it off the stage.
		if (w.held) el.textContent = drawOut(w.text, DRAWN);
		fit(el, host, 0.68);
		el.textContent = w.text;
		const [y, scale, , lean] = AT[d];
		const quick = (x: number) => new Spring(x, 380, 34);
		return { el, d, age: 0, y: quick(y * host.clientHeight), s: quick(scale), a: quick(0), r: quick(lean) };
	};
	// Copies trailing the word along its path: motion blur made of layers, which costs the compositor
	// next to nothing where a blur filter on type this size costs frames.
	const smear = (el: HTMLElement, from: number, to: number) => {
		for (let n = 1; n <= 3; n++) {
			const ghost = el.cloneNode(true) as HTMLElement;
			ghost.removeAttribute('data-singing');
			host.append(ghost);
			const at = (y: number, x: number, tall: number) => `translate(-50%,-50%) translateY(${y}px) scale(${x},${tall})`;
			ghost
				.animate(
					[
						{ opacity: 0.38 / n, transform: at(from, 1, 1) },
						{ opacity: 0, transform: at(to, 1 - 0.14 * n, 1.4 + 0.35 * n) }
					],
					{ duration: 180, delay: n * 14, easing: OUT, fill: 'both' }
				)
				.finished.then(() => ghost.remove(), () => ghost.remove());
		}
	};
	return {
		show(i) {
			const turned = shown >= -1 && i === shown + 1;
			shown = i;
			for (const [k, o] of live) {
				if (k >= i - 2 && k <= i + 1) continue;
				o.el.remove();
				live.delete(k);
			}
			const lasts = tl.words[i] ? tl.words[i].end - tl.words[i].start : 400;
			// Words faster than the trail would only pile copies on each other.
			if (turned && !light && !calm && lasts > 190) {
				const h = host.clientHeight;
				const left = live.get(i - 1);
				if (left) smear(left.el, 0, -0.3 * h);
				const coming = live.get(i);
				if (coming) smear(coming.el, 0.3 * h, 0);
			}
			for (let d = -2; d <= 1; d++) {
				const k = i + d;
				if (k < 0 || k >= tl.words.length) continue;
				let o = live.get(k);
				if (!o) {
					if (d === -2) continue;
					live.set(k, (o = born(k, turned && d === 1 ? 2 : d)));
				}
				if (d === 0 && (o.d !== 0 || !turned)) o.age = 0;
				o.d = d;
				const [y, scale, opacity, lean] = AT[d];
				for (const spring of [o.y, o.s, o.r]) Object.assign(spring, feel(lasts));
				for (const [spring, to] of [[o.y, y * host.clientHeight], [o.s, scale], [o.a, opacity], [o.r, lean]] as const) spring.aim(to);
				o.el.classList.toggle('kx-now', d === 0);
			}
			return live.get(i)?.el;
		},
		frame(dt, t, swell) {
			for (const [k, o] of live) {
				const w = tl.words[k];
				// The sung word keeps coming closer for as long as it lasts: nothing on screen stands still.
				const near = o.d === 0 && !calm ? 1 + 0.12 * Math.min(1, ((o.age += dt) * 1000) / Math.max(200, w.end - w.start)) : 1;
				const scale = step(o.s, dt, calm) * near * (o.d === 0 ? swell : 1);
				o.el.style.transform = `translate(-50%,-50%) translateY(${step(o.y, dt, calm)}px) perspective(900px) rotateX(${step(o.r, dt, calm)}deg) scale(${scale})`;
				o.el.style.opacity = String(Math.max(0, Math.min(1, step(o.a, dt, calm))));
				if (w.held) hold(o.el, w.text, o.d === 0 && !calm ? o.age : 0);
			}
		}
	};
}

/** The song as running text, a marker growing along the line being sung. */
function paragraph({ host, tl, calm }: Room): Scene {
	const p = make('div', '', 'kx-para');
	const spans = tl.words.map((w) => make('span', w.text));
	// A line wraps over two rows at most in practice; three leaves room for a long one.
	const marks = [0, 1, 2].map(() => ({
		el: make('div', '', 'kx-mark'), x: new Spring(0), y: new Spring(0), w: new Spring(0), up: false
	}));
	// The spaces sit between the spans, so the marker stops where its last word does.
	p.append(...marks.map((m) => m.el), ...spans.flatMap((el) => [el, ' ']));
	host.append(p);
	const scroll = new Spring(0, 90, 17);
	let first = true;
	return {
		show(i) {
			const at = Math.max(0, i);
			const row = tl.words[at].row;
			const rows: { top: number; left: number; w: number; h: number }[] = [];
			spans.forEach((el, k) => {
				const same = tl.words[k].row === row;
				const on = same && k <= i;
				el.classList.toggle('kx-line', same);
				el.classList.toggle('kx-hit', on);
				if (!on) return;
				const r = rows.find((r) => r.top === el.offsetTop);
				if (r) r.w = el.offsetLeft + el.offsetWidth - r.left;
				else rows.push({ top: el.offsetTop, left: el.offsetLeft, w: el.offsetWidth, h: el.offsetHeight });
			});
			marks.forEach((m, n) => {
				const r = rows[n];
				if (!r) {
					m.w.aim(0);
					m.up = false;
					return;
				}
				// A new mark starts where it belongs, an old one stretches.
				if (!m.up) [m.x.x, m.y.x, m.w.x, m.up] = [r.left, r.top, 0, true];
				m.x.aim(r.left - 5);
				m.y.aim(r.top);
				m.w.aim(r.w + 10);
				m.el.style.height = `${r.h}px`;
			});
			scroll.follow(-(spans[at].offsetTop + spans[at].offsetHeight / 2), host.clientHeight * 0.7, 0.1, first);
			first = false;
			return i >= 0 ? spans[at] : undefined;
		},
		frame(dt) {
			p.style.transform = `translateY(${step(scroll, dt, calm)}px)`;
			for (const m of marks)
				m.el.style.transform = `translate(${step(m.x, dt, calm)}px,${step(m.y, dt, calm)}px) scaleX(${Math.max(0, step(m.w, dt, calm)) / 100})`;
		}
	};
}

/** One word filling the stage, or the line set as a poster: a phrase to a row, each its own size. */
function pop({ host, tl, light, calm }: Room): Scene {
	let box: HTMLElement | undefined;
	let row = -1;
	let pile: HTMLElement[] = [];
	let shown = -1;
	let said: HTMLElement | undefined;
	let drawn: { el: HTMLElement; text: string; secs: number } | undefined;
	// A quick word lands without a bounce; a longer one takes its time.
	const enter = (el: Element, from: Keyframe, delay: number, lasts: number) =>
		el.animate(calm ? [{ opacity: 0 }, {}] : [from, { opacity: 1, transform: 'none' }], {
			duration: Math.max(220, Math.min(720, lasts * 1.2)),
			delay,
			easing: calm || lasts < 260 ? OUT : spring(),
			fill: 'both'
		});
	const leave = (el: Element, to: Keyframe) =>
		el.animate([{}, calm ? { opacity: 0 } : to], { duration: 260, easing: OUT, fill: 'forwards' })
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
				if (box) leave(box, { opacity: 0, transform: 'translateY(-28cqh) scale(.94)' });
				box = make('div', '', stacked ? (kind === 'strip' ? 'kx-pile kx-strips' : 'kx-pile') : `kx-mid kx-${kind}`);
				host.append(box);
				// The whole line is laid out at once, unseen, so no word ever jumps to make room.
				pile = [];
				if (stacked) {
					let phrase: HTMLElement | undefined;
					let length = 0;
					for (const x of tl.rows[row]) {
						if (!phrase || length + x.text.length > 8) {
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
				const dy = c.top + c.height * 0.66 - (a.top + a.height / 2);
				enter(el, { opacity: 0, transform: light ? 'translateY(.4em)' : `translate(${dx}px,${dy}px) scale(2.1)` }, n ? 40 : 0, w.end - w.start);
				if (light || calm || kind === 'strip') return el;
				// The words already down give way to the one landing, the nearest the most.
				for (const other of pile.slice(0, n)) {
					const ox = other.offsetLeft + other.offsetWidth / 2 - (el.offsetLeft + el.offsetWidth / 2);
					const oy = other.offsetTop - el.offsetTop;
					const push = 0.14 * Math.max(0, 1 - Math.hypot(ox, oy) / (el.offsetHeight * 4));
					if (push)
						other.animate(
							[{ translate: '0 0' }, { translate: `${Math.sign(ox) * push}em ${Math.sign(oy) * push}em`, offset: 0.35 }, { translate: '0 0' }],
							{ duration: 520, delay: 190, easing: OUT }
						);
				}
				return el;
			}
			for (const old of box!.children)
				leave(old, kind === 'letters'
					? { opacity: 0, transform: 'translateY(24cqh) rotate(4deg)' }
					: kind === 'solid'
					? { opacity: 0, transform: 'translateY(-26cqh) scale(1.35)' }
					: { opacity: 0, transform: 'translateX(38cqw) skewX(12deg)' });
			const el = (said = make('span', ''));
			if (kind === 'letters') {
				// The word bent along an arc, its letters flying in one after another, one in the accent.
				const text = w.held ? drawOut(w.text, DRAWN) : w.text;
				const chars = [...text].map((c) => el.appendChild(make('span', c, 'kx-ch')));
				chars[(w.n * 3 + 1) % chars.length].classList.add('kx-odd');
				box!.append(el);
				fit(el, host, 0.7);
				const step = Math.min(55, ((w.end - w.start) * 0.5) / chars.length);
				chars.forEach((c, k) => {
					const u = chars.length > 1 ? k / (chars.length - 1) - 0.5 : 0;
					c.style.translate = `0 ${u * u * 0.6}em`;
					c.style.rotate = `${u * 16}deg`;
					enter(c, { opacity: 0, transform: `translate(${u * -1.6}em,${k % 2 ? 0.9 : -1.2}em) rotate(${u * -110}deg) scale(1.7)` }, k * step, w.end - w.start);
				});
				drawn = undefined;
				return el;
			}
			const tall = el.appendChild(make('span', w.held ? drawOut(w.text, DRAWN) : w.text, 'kx-tall'));
			box!.append(el);
			fit(el, host, 0.7);
			// The poster word is stretched to the height of the stage, as far as it stays readable.
			if (kind === 'solid') tall.style.transform = `scaleY(${Math.max(1, Math.min(1.9, (host.clientHeight * 0.62) / el.offsetHeight))})`;
			tall.textContent = w.text;
			drawn = w.held && !calm ? { el: tall, text: w.text, secs: 0 } : undefined;
			enter(el, kind === 'solid'
				? { opacity: 0, transform: `translateY(22cqh) scale(.55) rotate(${w.n % 2 ? 7 : -7}deg)` }
				: { opacity: 0, transform: 'translateX(-40cqw) skewX(-20deg)' }, 90, w.end - w.start);
			return el;
		},
		frame(dt) {
			if (drawn) hold(drawn.el, drawn.text, (drawn.secs += dt));
		}
	};
}

/** The line set into a page of the song's other lines, the camera moving to it. */
function page({ host, tl, light, calm }: Room): Scene {
	let sheet: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	const cam = { x: new Spring(0, 130, 17), y: new Spring(0, 130, 17), s: new Spring(1, 110, 15) };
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
		const words = line.map((w) => make('span', `${w.text} `));
		p.append(...words, prose(2, 3));
		next.append(p);
		for (let n = 0; n < 7; n++) next.append(make('p', prose(n * 2 + 4, 4), n % 4 === 2 ? 'kx-lean' : ''));
		host.dataset.paper = String(at % 3);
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
			spans.forEach((el, k) => el.classList.toggle('kx-hit', i >= 0 && k <= w.n));
			const el = spans[w.n];
			const x = host.clientWidth / 2 - el.offsetLeft - el.offsetWidth / 2;
			const y = host.clientHeight / 2 - el.offsetTop - el.offsetHeight / 2;
			if (fresh) [cam.x.x, cam.y.x, cam.s.x] = [x + host.clientWidth * 0.22, y + host.clientHeight * 0.35, 0.9];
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

/** A pen's loop around a word, or two strokes under it, drawn after the word is written. */
const stroke = (loop: boolean) => {
	const ns = 'http://www.w3.org/2000/svg';
	const svg = document.createElementNS(ns, 'svg');
	svg.setAttribute('viewBox', '0 0 100 40');
	svg.setAttribute('preserveAspectRatio', 'none');
	if (!loop) svg.setAttribute('class', 'kx-under');
	const path = svg.appendChild(document.createElementNS(ns, 'path'));
	path.setAttribute('d', loop
		? 'M58 3C24 0 3 9 3 21C4 33 34 40 63 38C89 36 99 28 97 18C95 8 74 1 38 5'
		: 'M2 35C30 31 66 33 98 30M12 39C40 36 62 38 86 36');
	path.setAttribute('vector-effect', 'non-scaling-stroke');
	return svg;
};

/** The song written out by hand on ruled paper, each word as it is sung. */
function handwriting({ host, tl, calm }: Room): Scene {
	const note = make('div', '', 'kx-note');
	const spans: HTMLElement[] = [];
	for (const row of tl.rows) {
		const p = make('p', '');
		for (const w of row) {
			const el = make('span', w.text, 'kx-ink');
			// A hand never sets two words quite alike.
			const lean = ((spans.length * 7) % 5) - 2;
			el.style.rotate = `${lean * 0.5}deg`;
			el.style.translate = `0 ${((spans.length * 3) % 3) - 1}px`;
			// The word that closes every other line, and any held one, gets the pen a second time.
			if (w.held || (w.n === row.length - 1 && w.row % 2 === 0)) el.append(stroke(w.row % 4 === 0));
			spans.push(el);
			p.append(el, ' ');
		}
		note.append(p);
	}
	host.append(note);
	const scroll = new Spring(0, 70, 15);
	let written = -1;
	let first = true;
	return {
		show(i) {
			spans.forEach((el, k) => {
				if (k !== i) el.getAnimations().forEach((a) => a.cancel());
				el.classList.toggle('kx-hit', k <= i);
			});
			const at = Math.max(0, i);
			const el = spans[at];
			// The pen crosses the word in the time it is sung. A word already there stays as it is.
			if (i >= 0 && i !== written && !calm) {
				const lasts = Math.max(120, Math.min(1100, (tl.words[i].end - tl.words[i].start) * 0.9));
				el.animate([{ clipPath: 'inset(-30% 100% -30% -5%)' }, { clipPath: 'inset(-30% -8% -30% -5%)' }],
					{ duration: lasts, easing: 'cubic-bezier(.35,.1,.45,1)' });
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

/** Set like a magazine column: each word turns up from under its own line as it is sung. */
function editorial({ host, tl, calm }: Room): Scene {
	const column = make('div', '', 'kx-column');
	const spans: HTMLElement[] = [];
	const lines = tl.rows.map((row) => {
		const p = make('p', '');
		for (const w of row) {
			const slot = make('span', '', 'kx-slot');
			// A held word is set in the italic serif: the singer's stress, not a guess at the meaning.
			const roll = make('span', w.text, w.held ? 'kx-roll kx-held' : 'kx-roll');
			// The turn takes as long as the word does.
			roll.style.transitionDuration = `${calm ? 0 : Math.max(200, Math.min(700, w.end - w.start))}ms`;
			slot.append(roll);
			spans.push(roll);
			p.append(slot, ' ');
		}
		column.append(p);
		return p;
	});
	host.append(column);
	const scroll = new Spring(0, 90, 18);
	let first = true;
	return {
		show(i) {
			const row = tl.words[Math.max(0, i)].row;
			lines.forEach((p, n) => {
				p.classList.toggle('kx-now', n === row);
				p.classList.toggle('kx-next', n === row + 1);
			});
			spans.forEach((el, k) => el.classList.toggle('kx-hit', k <= i));
			scroll.follow(host.clientHeight * 0.48 - (lines[row].offsetTop + lines[row].offsetHeight / 2), host.clientHeight * 0.7, 0.05, first);
			first = false;
			return i >= 0 ? spans[i] : undefined;
		},
		frame(dt) {
			column.style.transform = `translateY(${step(scroll, dt, calm)}px)`;
		}
	};
}

/** Words joined end to end, every third turned a quarter, and the camera turning with them so the
 *  newest always reads upright and large. */
function rotor({ host, tl, light, calm }: Room): Scene {
	type Item = { el: HTMLElement; x: number; y: number; turn: number; w: number; h: number };
	/** How many words stay on the table behind the newest. */
	const KEPT = 6;
	const world = host.appendChild(make('div', '', 'kx-world'));
	const cam = { x: new Spring(0, 190, 25), y: new Spring(0, 190, 25), a: new Spring(0, 120, 16), s: new Spring(1, 160, 21) };
	let items: Item[] = [];
	let shown = -2;
	const place = (k: number) => {
		const w = tl.words[k];
		const tone = w.held ? ' kx-accent' : k % 4 === 1 ? ' kx-big' : k % 2 ? ' kx-second' : '';
		const el = world.appendChild(make('span', '', `kx-turn${tone}`));
		el.appendChild(make('span', w.text, 'kx-face'));
		const [wide, high] = [el.offsetWidth, el.offsetHeight];
		const prev = items[items.length - 1];
		let [x, y, turn] = [0, 0, 0];
		if (prev) {
			// Every third word turns a quarter, one way then the other.
			const side = k % 6 === 0 ? -1 : k % 3 === 0 ? 1 : 0;
			turn = prev.turn + side * 90;
			// Laid out in the previous word's own frame, past everything already on the table, so no
			// word ever lands on another.
			const a = (prev.turn * Math.PI) / 180;
			const [cos, sin] = [Math.round(Math.cos(a)), Math.round(Math.sin(a))];
			const frame = (o: Item) => {
				const flat = (o.turn - prev.turn) % 180 === 0;
				return { u: o.x * cos + o.y * sin, v: o.y * cos - o.x * sin, w: flat ? o.w : o.h, h: flat ? o.h : o.w };
			};
			const laid = items.map(frame);
			const last = frame(prev);
			const [lw, lh] = side ? [high, wide] : [wide, high];
			const gap = high * 0.06;
			const u = side > 0 ? Math.max(...laid.map((o) => o.u + o.w / 2)) + lw / 2 + gap
				: side < 0 ? Math.min(...laid.map((o) => o.u - o.w / 2)) - lw / 2 - gap
				: last.u - last.w / 2 + lw / 2;
			const v = side > 0 ? last.v - last.h / 2 + lh / 2
				: side < 0 ? last.v + last.h / 2 - lh / 2
				: Math.max(...laid.map((o) => o.v + o.h / 2)) + lh / 2;
			x = u * cos - v * sin;
			y = u * sin + v * cos;
		}
		el.style.transform = `translate(${x}px,${y}px) translate(-50%,-50%) rotate(${turn}deg)`;
		items.push({ el, x, y, turn, w: wide, h: high });
		while (items.length > KEPT) items.shift()!.el.remove();
	};
	return {
		show(i) {
			if (i === shown) return items[items.length - 1]?.el.firstElementChild as HTMLElement | undefined;
			const next = shown >= -1 && i === shown + 1;
			shown = i;
			if (!next) {
				world.replaceChildren();
				items = [];
				for (let k = Math.max(0, i - 3); k <= i; k++) place(k);
			} else if (i >= 0) place(i);
			const now = items[items.length - 1];
			if (!now) return;
			items.forEach((o, n) => (o.el.style.opacity = String(Math.max(0.2, 1 - (items.length - 1 - n) * 0.2))));
			for (const c of [cam.x, cam.y, cam.a, cam.s]) Object.assign(c, feel(tl.words[i].end - tl.words[i].start));
			const zoom = Math.min(2.2, (host.clientWidth * 0.56) / now.w, (host.clientHeight * 0.4) / now.h, next ? cam.s.to * 1.7 : Infinity);
			for (const [spring, to] of [[cam.x, now.x], [cam.y, now.y], [cam.a, now.turn], [cam.s, zoom]] as const)
				next ? spring.aim(to) : spring.set(to);
			if (next && !calm && !light)
				now.el.firstElementChild!.animate([{ opacity: 0, scale: 1.6 }, { opacity: 1, scale: 1 }], {
					duration: Math.max(110, Math.min(340, (tl.words[i].end - tl.words[i].start) * 0.7)),
					easing: spring()
				});
			return now.el.firstElementChild as HTMLElement;
		},
		frame(dt) {
			const [x, y, a, s] = [cam.x, cam.y, cam.a, cam.s].map((c) => step(c, dt, calm));
			world.style.transform = `scale(${s}) rotate(${-a}deg) translate(${-x}px,${-y}px)`;
		}
	};
}

/** Public-domain plates (Redouté, Audubon), their paper turned white so they sit on ours. */
const PRINTS = ['anemon', 'burung', 'mawar', 'lonceng'];
const CUTS = ['label', 'pen', 'book', 'big', 'type', 'marker'];

/** A scrapbook page: prints pasted around, the cover taped in as a photograph, and the line set
 *  across it in cut-out labels, the pen, the book italic and the display serif. */
function collage({ host, tl, calm }: Room): Scene {
	const board = host.appendChild(make('div', '', 'kx-board'));
	const prints = ['kx-print kx-first', 'kx-print kx-second-print'].map((cls) => {
		const img = board.appendChild(make('div', '', cls)).appendChild(document.createElement('img'));
		img.alt = '';
		return img;
	});
	board.append(make('div', '', 'kx-photo'));
	const line = board.appendChild(make('p', '', 'kx-cuts'));
	const push = new Spring(1, 30, 11);
	let spans: HTMLElement[] = [];
	let row = -1;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				// Fresh prints every four lines.
				prints.forEach((img, n) => {
					const src = `/kolase/${PRINTS[(Math.floor(row / 4) + n) % PRINTS.length]}.webp`;
					if (img.getAttribute('src') !== src) img.src = src;
				});
				spans = tl.rows[row].map((x, k) => make('span', x.text, `kx-cut kx-cut-${CUTS[(k + row) % CUTS.length]}`));
				const last = spans[spans.length - 1];
				if (row % 2 === 0) last.append(stroke(row % 4 === 0));
				spans.forEach((el, k) => {
					const lasts = tl.rows[row][k].end - tl.rows[row][k].start;
					el.style.transitionDuration = `${calm ? 0 : Math.max(90, Math.min(360, lasts * 0.8))}ms`;
				});
				line.style.fontSize = '';
				line.replaceChildren(...spans.flatMap((el) => [el, ' ']));
				for (const el of spans) {
					const over = el.offsetWidth / (line.clientWidth * 0.86);
					if (over <= 1) continue;
					el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) / over}px`;
					el.style.setProperty('--kx-tip', '0deg');
				}
				const over = line.offsetHeight / (host.clientHeight * 0.7);
				if (over > 1) line.style.fontSize = `${parseFloat(getComputedStyle(line).fontSize) / Math.sqrt(over)}px`;
				// The camera settles onto each new line.
				push.set(1.07);
				push.aim(1);
			}
			spans.forEach((el, k) => el.classList.toggle('kx-hit', i >= 0 && k <= w.n));
			return i >= 0 ? spans[w.n] : undefined;
		},
		frame(dt) {
			board.style.transform = `scale(${step(push, dt, calm)})`;
		}
	};
}

/** Minutes and seconds into the song. */
const clock = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;

/** The line typed into a screen as it is sung: a search field, a chat, a lock screen, a new one
 *  every four lines. Drawn here, with nobody's logo. The camera follows what is being typed. */
function screens({ host, tl, calm }: Room): Scene {
	type Typed = { el: HTMLElement; text: string; age: number; secs: number; shown: number };
	const world = host.appendChild(make('div', '', 'kx-screen'));
	const cam = { x: new Spring(0, 60, 14), y: new Spring(0, 60, 14), s: new Spring(1, 45, 12) };
	const line = (r: number) => tl.rows[r].map((w) => w.text).join(' ');
	let row = -1;
	let kind = '';
	let typing: Typed[] = [];
	let box = world;
	let field = world;
	let said: HTMLElement | undefined;
	let age = 0;
	let lasts = 1000;
	/** Where the camera looks and how close, from where things now are. */
	const look = (set: boolean) => {
		if (!said) return;
		let [x, y] = [0, 0];
		for (let n: HTMLElement | null = field; n && n !== world; n = n.offsetParent as HTMLElement | null)
			[x, y] = [x + n.offsetLeft, y + n.offsetTop];
		const [W, H] = [host.clientWidth, host.clientHeight];
		let [fx, fy, s, at] = [W / 2, H / 2, 1, 0.5];
		if (kind === 'cari') {
			const end = said.offsetLeft + said.offsetWidth;
			const two = field.offsetHeight > said.offsetHeight * 1.6;
			const wide = two ? field.offsetWidth : Math.max(end, W * 0.3);
			[fx, fy, s, at] = [x + wide / 2, y + field.offsetHeight / 2, Math.min(1.55, (W * 0.74) / wide), 0.54];
		} else if (kind === 'obrolan') {
			[fx, fy, s, at] = [x + field.offsetWidth / 2, y + field.offsetHeight / 2, Math.min(1.4, (W * 0.62) / field.offsetWidth), 0.56];
			// Both sides of the talk stay in the picture.
			fx = W / 2 + (fx - W / 2) * 0.5;
		} else s = 1.04;
		const to = [W / 2 - fx * s, H * at - fy * s, s];
		[cam.x, cam.y, cam.s].forEach((c, n) => (set ? c.set(to[n]) : c.aim(to[n])));
	};
	/** One line's place on the screen, empty and ready to be typed into. */
	const add = (r: number): HTMLElement => {
		if (kind === 'cari') {
			const find = box;
			find.replaceChildren(make('p', 'Lantun', 'kx-brand'));
			const bar = find.appendChild(make('div', '', 'kx-bar'));
			bar.append(make('i', '', 'kx-lens'));
			const text = bar.appendChild(make('div', '', 'kx-field'));
			// The line to come, offered as the next thing to search for.
			const next = find.appendChild(make('div', '', 'kx-suggest'));
			for (let k = r + 1; k < Math.min(tl.rows.length, r + 3); k++) next.appendChild(make('p', line(k))).prepend(make('i', '', 'kx-lens'));
			return text;
		}
		if (kind === 'obrolan') {
			const turn = box.appendChild(make('div', '', Math.floor(r / 2) % 2 ? 'kx-msg' : 'kx-msg kx-mine'));
			const bubble = turn.appendChild(make('div', '', 'kx-bubble'));
			turn.append(make('small', clock(tl.rows[r][0].start)));
			return bubble;
		}
		const card = box.appendChild(make('div', '', 'kx-note-card'));
		card.append(make('i', '', 'kx-art'));
		const body = card.appendChild(make('div', ''));
		body.append(make('small', `Lantun  ·  ${clock(tl.rows[r][0].start)}`));
		return body.appendChild(make('p', ''));
	};
	const build = (r: number) => {
		kind = screenOf(r);
		host.dataset.screen = kind;
		world.replaceChildren();
		if (kind === 'kunci') world.append(make('p', '', 'kx-clock'));
		box = world.appendChild(make('div', '', kind === 'cari' ? 'kx-find' : kind === 'obrolan' ? 'kx-talk' : 'kx-lock'));
		if (kind === 'cari') world.append(make('i', '', 'kx-pointer'));
		// What was already sung on this screen is there when it opens.
		if (kind !== 'cari') for (let k = Math.max(0, r - 3); k < r; k++) add(k).textContent = line(k);
	};
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			const fresh = w.row !== row;
			if (fresh) {
				const next = w.row === row + 1 && screenOf(w.row) === kind;
				if (!next) build(w.row);
				row = w.row;
				for (const t of typing) t.el.textContent = t.text;
				typing = [];
				field = add(row);
				if (kind !== 'cari') while (box.children.length > 4) box.firstElementChild!.remove();
				if (kind === 'kunci') {
					[...box.children].reverse().forEach((c, n) => ((c as HTMLElement).dataset.age = String(n)));
					world.firstElementChild!.textContent = clock(tl.rows[row][0].start);
				}
				lasts = Math.max(800, tl.rows[row][tl.rows[row].length - 1].end - tl.rows[row][0].start);
				said = undefined;
				age = 0;
			}
			for (const x of tl.rows[row].slice(typing.length, i < 0 ? 0 : w.n + 1)) {
				const el = field.appendChild(make('span', ''));
				field.append(' ');
				said = el;
				// A whole line is typed briskly: its letters are not claimed to be on time.
				const secs = tl.timed ? Math.min(0.45, (x.end - x.start) / 1400) : Math.min(1.6, (x.end - x.start) / 1700);
				typing.push({ el, text: x.text, age: x.n < w.n || calm ? 9 : 0, secs: Math.max(0.05, secs), shown: -1 });
			}
			field.querySelector('.kx-caret')?.remove();
			field.append(make('i', '', 'kx-caret'));
			said ??= field.firstElementChild as HTMLElement;
			look(fresh);
			return typing.length ? said : undefined;
		},
		frame(dt) {
			let moved = false;
			for (const t of typing) {
				const n = Math.ceil(t.text.length * Math.min(1, (t.age += dt) / t.secs));
				if (n === t.shown) continue;
				t.shown = n;
				t.el.textContent = t.text.slice(0, n);
				moved = true;
			}
			if (moved) {
				look(false);
				const pointer = world.querySelector<HTMLElement>('.kx-pointer');
				const last = typing[typing.length - 1].el;
				if (pointer) {
					let [x, y] = [last.offsetWidth, last.offsetHeight];
					for (let n: HTMLElement | null = last; n && n !== world; n = n.offsetParent as HTMLElement | null)
						[x, y] = [x + n.offsetLeft, y + n.offsetTop];
					pointer.style.translate = `${x}px ${y}px`;
				}
			}
			// The camera keeps closing in for as long as the line lasts.
			const close = calm ? 1 : 1 + 0.06 * Math.min(1, ((age += dt) * 1000) / lasts);
			const [x, y, s] = [cam.x, cam.y, cam.s].map((c) => step(c, dt, calm));
			const [W, H] = [host.clientWidth / 2, host.clientHeight / 2];
			world.style.transform = `translate(${W + (x - W) * close}px,${H + (y - H) * close}px) scale(${s * close})`;
		}
	};
}

/** A page at dusk: each line set tight as one piece, its longest word large, the small words tucked
 *  against it and the last written in a fine script. Every third line is justified instead. */
function dusk({ host, tl, light, calm }: Room): Scene {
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
		const next = make('div', '', texts.length > 8 ? 'kx-dusk kx-long' : 'kx-dusk');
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
			part('kx-set', 0, texts.length);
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

export const SCENES = {
	layar: screens,
	senja: dusk,
	kolase: collage,
	putar: rotor,
	roda: reel,
	paragraf: paragraph,
	pop,
	halaman: page,
	tulisan: handwriting,
	editorial
};
