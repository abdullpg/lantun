// The kinetic styles. Each builds its own nodes inside the host (styled by KineticStage.svelte,
// `.kx-*`), is told which word is being sung, and moves what it must on every frame. Only
// `transform`, `opacity` and the odd `filter` change per frame: nothing is laid out again.
import { Spring, springFor, type Timeline, type Word } from './core.ts';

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

/** Words queued into the distance; the sung one flies past the camera. */
function tunnel({ host, tl, light, calm }: Room): Scene {
	type Item = { k: number; d: number; age: number; el: HTMLElement; x: Spring; y: Spring; s: Spring; a: Spring; r: Spring };
	// x and y as shares of the stage, scale, opacity, seconds it trails the lead.
	const AT = [
		[0, 0.03, 1, 1, 0],
		[0.11, -0.18, 0.46, 0.85, 0.05],
		[0.06, -0.28, 0.29, 0.5, 0.09],
		[0.03, -0.35, 0.2, 0.25, 0.11]
	];
	const live = new Map<number, Item>();
	const gone: Item[] = [];
	const born = (k: number): Item => {
		const el = make('div', tl.words[k].text, 'kx-word kx-queue');
		host.append(el);
		fit(el, host, 0.82);
		const [x, y, s] = AT[3];
		return {
			k, d: 3, age: 0, el,
			x: new Spring((k % 2 ? 1 : -1) * x * host.clientWidth),
			y: new Spring((y - 0.05) * host.clientHeight),
			s: new Spring(s * 0.6), a: new Spring(0, 120, 22), r: new Spring(0)
		};
	};
	const paint = (o: Item, dt: number, t: number, swell = 1) => {
		const word = tl.words[o.k];
		// The lead keeps coming towards the camera for as long as it is sung, further if it is held.
		const lasts = Math.max(200, word.end - word.start);
		const lead = o.d === 0 && !calm ? 1 + (lasts > 1200 ? 0.17 : 0.08) * Math.min(1, ((o.age += dt) * 1000) / lasts) : 1;
		const sway = light || calm ? 0 : 3;
		const x = step(o.x, dt, calm) + Math.sin(t * 0.9 + o.d * 0.5) * sway;
		const y = step(o.y, dt, calm) + Math.cos(t * 0.7 + o.d) * sway * 0.7;
		o.el.style.transform = `translate(-50%,-50%) translate(${x}px,${y}px) rotate(${step(o.r, dt, calm)}deg) scale(${step(o.s, dt, calm) * lead * (o.d === 0 ? swell : 1)})`;
		o.el.style.opacity = String(Math.max(0, Math.min(1, step(o.a, dt, calm))));
	};
	return {
		show(i) {
			const word = tl.words[i];
			const soon = word ? ((word.end - word.start) / 1000) * 0.3 : 0;
			for (const [k, o] of live) {
				if (k >= i && k <= i + 3) continue;
				live.delete(k);
				gone.push(o);
				o.d = -1;
				// Sung: it lifts away and is gone at once, clear of the line that is coming and of the
				// translation below.
				o.x.aim(o.x.x + (k % 2 ? 30 : -30));
				o.y.aim(-host.clientHeight * 0.16);
				o.s.aim(light ? 1.1 : 1.3);
				o.a.k = 520;
				o.a.c = 46;
				o.a.aim(0);
			}
			for (let d = 3; d >= 0; d--) {
				const k = i + d;
				if (k < 0 || k >= tl.words.length) continue;
				let o = live.get(k);
				if (!o) live.set(k, (o = born(k)));
				const [x, y, s, a, wait] = AT[d];
				const side = k % 2 ? 1 : -1;
				const delay = Math.min(wait, soon);
				if (d === 0 && o.d !== 0) {
					o.age = 0;
					const feel = springFor(tl.words[k].end - tl.words[k].start);
					for (const s of [o.x, o.y, o.s]) Object.assign(s, feel);
				}
				o.d = d;
				o.x.aim(side * x * host.clientWidth, delay);
				o.y.aim(y * host.clientHeight, delay);
				o.s.aim(s, delay);
				o.a.aim(a, delay);
				o.r.aim(d ? side * 1.6 : 0, delay);
				o.el.classList.toggle('kx-far', d > 1);
			}
			return live.get(i)?.el;
		},
		frame(dt, t, swell) {
			for (const o of live.values()) paint(o, dt, t, swell);
			for (let n = gone.length; n--; ) {
				paint(gone[n], dt, t);
				if (gone[n].a.x < 0.02) gone.splice(n, 1)[0].el.remove();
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

/** One big word at a time, or a line stacking up word by word. */
function pop({ host, tl, light, calm }: Room): Scene {
	let box: HTMLElement | undefined;
	let row = -1;
	let pile: HTMLElement[] = [];
	let shown = -1;
	let said: HTMLElement | undefined;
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
			const kind = (['pile', 'solid', 'slide'] as const)[w.row % 3];
			if (w.row !== row) {
				row = w.row;
				if (box) leave(box, { opacity: 0, transform: 'translateY(-28cqh) scale(.94)' });
				box = make('div', '', kind === 'pile' ? 'kx-pile' : `kx-mid kx-${kind}`);
				host.append(box);
				// The whole line is laid out at once, unseen, so no word ever jumps to make room.
				pile = kind === 'pile' ? tl.rows[row].map((x) => make('span', x.text)) : [];
				// Real spaces, so the browser can balance the lines.
				box.append(...pile.flatMap((el) => [el, ' ']));
			}
			const n = i - tl.rows[row][0].n - tl.words.findIndex((x) => x.row === row);
			if (kind === 'pile') {
				// A jump into the middle of a line shows what was already sung.
				pile.forEach((el, k) => (el.style.opacity = k < n ? '1' : ''));
				const el = (said = pile[n]);
				const a = el.getBoundingClientRect();
				const c = host.getBoundingClientRect();
				const dx = c.left + c.width / 2 - (a.left + a.width / 2);
				const dy = c.top + c.height * 0.66 - (a.top + a.height / 2);
				enter(el, { opacity: 0, transform: light ? 'translateY(.4em)' : `translate(${dx}px,${dy}px) scale(2.1)` }, n ? 40 : 0, w.end - w.start);
				if (light || calm) return el;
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
				leave(old, kind === 'solid'
					? { opacity: 0, transform: 'translateY(-26cqh) scale(1.35)' }
					: { opacity: 0, transform: 'translateX(38cqw) skewX(12deg)' });
			const el = (said = make('span', w.text));
			box!.append(el);
			fit(el, host, 0.9);
			enter(el, kind === 'solid'
				? { opacity: 0, transform: `translateY(22cqh) scale(.55) rotate(${w.n % 2 ? 7 : -7}deg)` }
				: { opacity: 0, transform: 'translateX(-40cqw) skewX(-20deg)' }, 90, w.end - w.start);
			return el;
		},
		frame() {}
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

export const SCENES = {
	terowongan: tunnel,
	paragraf: paragraph,
	pop,
	halaman: page,
	tulisan: handwriting,
	editorial
};
