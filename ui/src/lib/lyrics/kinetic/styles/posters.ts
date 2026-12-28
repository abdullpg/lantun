// Four poster looks (`../css/posters.css`): a stacked block, a printed sheet, pastel balloons and a
// night the camera travels across. A line is never swapped where it stands: the old one is carried
// off as the new one comes, and nothing moves up or down.
import { SMALL } from '../core.ts';
import { OUT, arrive, leaveAside, make, type Room, type Scene } from './common.ts';

// Asked for early: a line measured in a fallback face would be set at the wrong size.
if (typeof document !== 'undefined')
	for (const face of ["900 40px 'Kx Lebar'", "40px 'Kx Poster'", "40px 'Kx Script'", "40px 'Kx Quirk'"]) document.fonts?.load(face);

export type Line = {
	/** The line's words, in order: build one element for each and give them back. */
	build(texts: string[], row: number): HTMLElement[];
	/** A word just lit. */
	lit?(el: HTMLElement, k: number): void;
};

export function sung({ tl, calm }: Room, line: Line): Scene {
	let row = -1;
	let spans: HTMLElement[] = [];
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				spans = line.build(tl.timed ? tl.rows[row].map((x) => x.text.trim()) : tl.rows[row][0].text.trim().split(/\s+/), row);
			}
			spans.forEach((el, k) => {
				if (i < 0 || (tl.timed && k > w.n) || el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				// A line timed as a whole still arrives word by word.
				if (!calm)
					el.animate([{ opacity: 0, scale: 1.6, filter: 'blur(0.2em)' }, { opacity: 1, scale: 1, filter: 'blur(0)' }],
						{ duration: 260, delay: tl.timed ? 0 : k * 90, easing: OUT, fill: 'backwards' });
				line.lit?.(el, k);
			});
			return undefined;
		},
		frame() {}
	};
}

/** The field a look is printed on, and the room its words have: the stage, or only the card. */
export function sheet({ host }: Room, name: string) {
	const field = host.appendChild(make('div', '', `kx-p kx-p-${name}`));
	const stage = host.closest<HTMLElement>('.kx-stage');
	return {
		field,
		/** The translation under it is written in the same ink. */
		ink: (ink: string) => stage?.style.setProperty('--kx-brat-ink', ink),
		room(): [number, number] {
			const card = host.hasAttribute('data-sheet') && stage?.hasAttribute('data-auto');
			return card ? [field.clientWidth * 0.86, field.clientHeight * 0.8] : [host.clientWidth * 0.8, host.clientHeight * 0.7];
		}
	};
}
/** The angle each line is shot from, and how the camera moves while it is up: straight in, from
 *  one side, tilted and drawing back, from the other, from below. */
const CAMERA = [
	['scale(1)', 'scale(1.1)'],
	['perspective(1100px) rotateY(-19deg)', 'perspective(1100px) rotateY(-3deg) scale(1.05)'],
	['rotate(-6deg) scale(1.14)', 'rotate(-1deg) scale(0.96)'],
	['perspective(1100px) rotateY(19deg)', 'perspective(1100px) rotateY(3deg) scale(1.05)'],
	['perspective(900px) rotateX(18deg) scale(0.9)', 'perspective(900px) rotateX(2deg) scale(1.05)']
].map((pair) => pair.map((transform) => ({ transform })));
const moves = new WeakMap<HTMLElement, Animation>();
/** The old line slides off as the new one slides in. */
export function turn({ tl, calm, lap = 0 }: Room, field: HTMLElement, old: HTMLElement | undefined, row: number) {
	if (old) {
		// The copy left behind starts where the camera had got to.
		moves.get(old)?.commitStyles();
		leaveAside(old, calm, '100cqw');
		old.remove();
	}
	const next = field.appendChild(make('div', '', 'kx-p-line'));
	const words = tl.rows[row];
	const ms = Math.max(1400, Math.min(8000, words[words.length - 1].end - words[0].start + 400));
	if (!calm) moves.set(next, next.animate(CAMERA[(row + lap) % CAMERA.length], { duration: ms, easing: 'cubic-bezier(.2,.5,.4,1)', fill: 'forwards' }));
	return { next, come: () => old && arrive(next, calm, '100cqw') };
}
/** Shrink a line set in `em` until it is inside its room. */
export function inside(el: HTMLElement, [wide, high]: [number, number]) {
	for (let n = 0; n < 6; n++) {
		const over = Math.max(el.scrollWidth / wide, el.offsetHeight / high);
		if (over <= 1.01) return;
		el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) / Math.max(1.04, over)}px`;
	}
}
export const bare = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
/** Which word carries the line: the longest. */
export const key = (texts: string[]) => texts.reduce((best, t, k) => (bare(t).length > bare(texts[best]).length ? k : best), 0);

/** Wide capitals stacked into one block, every row as wide as the others. */
export function blok(room: Room): Scene {
	const on = sheet(room, 'blok');
	let line: HTMLElement | undefined;
	return sung(room, {
		build(texts, row) {
			const { next, come } = turn(room, on.field, line, row);
			line = next;
			const flip = Math.floor(row / 4) % 2 === 1;
			on.field.toggleAttribute('data-flip', flip);
			on.ink(flip ? '#f7f8ff' : '#3a46f0');
			const [wide, high] = on.room();
			// Too much to stack: it is said quietly instead, the way the loud part is answered.
			const quiet = texts.length > 14;
			next.toggleAttribute('data-quiet', quiet);
			const spans = texts.map((t) => make('span', t));
			if (quiet) {
				next.append(...spans.flatMap((el) => [el, ' ']));
				inside(next, [wide, high]);
			} else {
				const all = texts.join(' ').length;
				const count = texts.length < 3 ? texts.length : Math.min(4, Math.max(2, Math.round(Math.sqrt(all / 5))));
				// Stacked even, one word given a row of its own, or the whole block tipped.
				const shape = texts.length < 3 ? 'rata' : (['rata', 'besar', 'miring'] as const)[(row + (room.lap ?? 0)) % 3];
				next.dataset.v = shape;
				const big = key(texts);
				const rows: HTMLElement[] = [];
				let used = Infinity;
				texts.forEach((t, k) => {
					const alone = shape === 'besar' && (k === big || k === big + 1);
					if (alone || used + t.length / 2 > all / count) {
						rows.push(next.appendChild(make('div', '', 'kx-p-row')));
						used = 0;
					}
					used += t.length + 1;
					rows[rows.length - 1].append(spans[k], ' ');
				});
				const block = Math.min(wide * 0.92, high * 2);
				for (const [n, r] of rows.entries()) {
					r.style.fontSize = '100px';
					r.style.fontSize = `${Math.min((100 * block) / Math.max(1, r.offsetWidth), (high * (shape === 'besar' ? 1.3 : 1)) / Math.max(1.6, rows.length))}px`;
					r.style.rotate = `${(n % 2 ? 1 : -1) * (2 + (row % 3))}deg`;
				}
				const over = next.offsetHeight / high;
				if (over > 1) for (const r of rows) r.style.fontSize = `${parseFloat(r.style.fontSize) / over}px`;
				if (shape === 'besar')
					for (const r of rows) if (!r.contains(spans[big])) r.style.fontSize = `${parseFloat(r.style.fontSize) * 0.45}px`;
			}
			come();
			return spans;
		}
	});
}

/** Photographs of small things (CC0, THIRD-PARTY-NOTICES.md) rather than drawn shapes. */
export const THINGS = ['/benda/bebek.webp', '/benda/kelereng.webp', '/benda/dadu.webp', '/retro/kaset.webp', '/benda/jepitan.webp', '/retro/piringan.webp'];
export function thing(into: HTMLElement, n: number, cls: string) {
	const img = into.appendChild(document.createElement('img'));
	img.src = THINGS[n % THINGS.length];
	img.alt = '';
	img.className = `kx-p-thing ${cls}`;
	return img;
}

/** Red and black ink on white: a word said over and over swarms the sheet, another line frames the
 *  cover like a print stuck on it, the rest are set as a poster. */
export function cetak(room: Room): Scene {
	const on = sheet(room, 'cetak');
	let line: HTMLElement | undefined;
	return sung(room, {
		build(texts, row) {
			const { next, come } = turn(room, on.field, line, row);
			line = next;
			on.ink('#14100f');
			const said = texts.map(bare);
			const again = said.find((t, k) => t.length > 1 && !SMALL.test(t) && said.indexOf(t) !== k);
			const mode = again || texts.length === 1 ? 'kerumun' : (row + (room.lap ?? 0)) % 3 === 1 ? 'bingkai' : 'poster';
			next.dataset.mode = mode;
			next.dataset.v = (['tengah', 'kiri', 'stabilo'] as const)[Math.floor(row / 2) % 3];
			const big = key(texts);
			const spans = texts.map((t, k) => make('span', t, k === big ? 'kx-p-key' : ''));
			const words = make('p', '');
			words.append(...spans.flatMap((el) => [el, ' ']));
			const [wide, high] = on.room();
			if (mode === 'bingkai') {
				const frame = next.appendChild(make('div', '', 'kx-p-frame'));
				frame.appendChild(make('div', '', 'kx-p-photo'));
				frame.appendChild(words);
				// Hung up on a line, with whatever was lying about beside it.
				thing(frame, 4, 'kx-p-hang');
				thing(next, row, 'kx-p-near kx-p-near-a');
				thing(next, row + 1, 'kx-p-near kx-p-near-b');
			} else {
				next.appendChild(words);
				if (mode === 'kerumun') {
					const ring = next.appendChild(make('div', '', 'kx-p-swarm'));
					const word = texts[again ? said.indexOf(again) : big];
					for (let k = 0; k < 14; k++) {
						const copy = ring.appendChild(make('i', word));
						const a = (k / 14) * Math.PI * 2;
						const far = k % 2 ? 1 : 0.78;
						copy.style.left = `${50 + Math.cos(a) * 40 * far}%`;
						copy.style.top = `${50 + Math.sin(a) * 40 * far}%`;
						copy.style.fontSize = `${2 + ((k * 7) % 5)}cqmin`;
						copy.style.rotate = `${((k * 37) % 60) - 30}deg`;
						if (!room.calm) copy.animate([{ opacity: 0, scale: 0 }, { opacity: 1, scale: 1 }], { duration: 240, delay: k * 55, easing: OUT, fill: 'backwards' });
					}
				}
				inside(words, [mode === 'kerumun' ? wide * 0.62 : wide, high * 0.75]);
			}
			come();
			return spans;
		}
	});
}

/** A pink or cream field by turns, small things drifting over it, one word of the line set tall. */
export function balon(room: Room): Scene {
	const on = sheet(room, 'balon');
	const things = [0, 1, 2, 3].map((k) => thing(on.field, k, `kx-p-float kx-p-float-${k}`));
	let line: HTMLElement | undefined;
	return sung(room, {
		build(texts, row) {
			const { next, come } = turn(room, on.field, line, row);
			line = next;
			on.field.toggleAttribute('data-flip', row % 2 === 1);
			// Other things every few lines, so it is not the same shelf all song.
			things.forEach((img, k) => {
				const src = THINGS[(Math.floor(row / 3) * 2 + k) % THINGS.length];
				if (img.getAttribute('src') === src) return;
				img.src = src;
				if (!room.calm) img.animate([{ opacity: 0, scale: 0.6 }, { opacity: 1, scale: 1 }], { duration: 420, easing: OUT });
			});
			on.ink(row % 2 ? '#c8385f' : '#fff6ee');
			const big = key(texts);
			const spans = texts.map((t, k) => make('span', t, k === big ? 'kx-p-key' : ''));
			next.dataset.v = (['tinggi', 'kiri', 'gemuk'] as const)[(row + (room.lap ?? 0)) % 3];
			const words = next.appendChild(make('p', ''));
			words.append(...spans.flatMap((el) => [el, ' ']));
			inside(words, on.room());
			come();
			return spans;
		}
	});
}

/** Words that are drawn as well as written, and the drawing. */
const DRAWINGS: readonly [RegExp, string, string][] = [
	[/^(eyes?|see|look(ing)?|mata|lihat|pandang(an)?)$/, 'mata', '<path class="f" d="M4 30Q50-6 96 30Q50 66 4 30Z"/><circle class="i" cx="50" cy="30" r="17"/><circle class="p" cx="50" cy="30" r="7"/>'],
	[/^(moon|night|bulan|malam)$/, 'bulan', '<path class="f" d="M62 4A27 27 0 1 0 62 56A34 34 0 0 1 62 4Z"/>'],
	[/^(love|heart|cinta|hati|sayang)$/, 'hati', '<path class="i" d="M50 55C10 32 14 6 32 6c10 0 16 6 18 12 2-6 8-12 18-12 18 0 22 26-18 49z"/>']
];
const SHUT = /\b(close|shut|tutup|pejam(kan)?|terpejam)\b/i;

/** A dashed curve of light from where one word ends to where the next begins, a bright point at
 *  each end. Coordinates are px from the world's left edge and middle line. */
function thread(into: HTMLElement, x0: number, y0: number, x1: number, y1: number, bow: number) {
	const ns = 'http://www.w3.org/2000/svg';
	const svg = into.appendChild(document.createElementNS(ns, 'svg'));
	svg.setAttribute('class', 'kx-p-thread');
	const put = (tag: string, set: Record<string, string>) => {
		const el = svg.appendChild(document.createElementNS(ns, tag));
		for (const [name, value] of Object.entries(set)) el.setAttribute(name, value);
	};
	put('path', { d: `M${x0} ${y0}Q${(x0 + x1) / 2} ${(y0 + y1) / 2 + bow} ${x1} ${y1}` });
	for (const [x, y] of [[x0, y0], [x1, y1]]) put('circle', { cx: String(x), cy: String(y), r: '3.5' });
	svg.dataset.from = String(x0);
	svg.dataset.to = String(x1);
	return svg;
}

/** Glowing serif on a night sky: the words stand along one long way and the camera travels it, a
 *  dashed thread from each to the next. */
export function angkasa(room: Room): Scene {
	const { calm } = room;
	const on = sheet(room, 'angkasa');
	on.field.appendChild(make('i', '', 'kx-p-stars'));
	const world = on.field.appendChild(make('div', '', 'kx-p-world'));
	/** Where the next word goes, in px along the way. */
	let x = 0;
	/** Where the last word ended, for the thread to the next: it runs on from line to line. */
	let end: [number, number] | undefined;
	const lines: HTMLElement[] = [];
	/** A wide shot, a close one, a plain one, by line. */
	let zoom = 1;
	const look = (el: HTMLElement) => {
		const said = [...el.parentElement!.querySelectorAll<HTMLElement>('span.kx-hit')];
		const room_ = on.room()[0];
		if (!said.includes(el)) said.push(el);
		// Back as far as the screen needs, but not so far the words are lost: past that the oldest go.
		while (said.length > 4 || (said.length > 1 && said[said.length - 1].offsetLeft + said[said.length - 1].offsetWidth - said[0].offsetLeft > room_ / 0.7)) said.shift();
		const from = said[0].offsetLeft;
		const to = Math.max(...said.map((s) => s.offsetLeft + s.offsetWidth));
		const near = Math.min(zoom, room_ / Math.max(1, to - from));
		world.style.scale = String(near);
		world.style.translate = `${near * (on.field.clientWidth / 2 - (from + to) / 2)}px 0`;
		for (const n of world.querySelectorAll<HTMLElement>('span, .kx-p-art')) n.toggleAttribute('data-far', !said.includes(n) && n.offsetLeft < from);
		for (const n of world.querySelectorAll<SVGElement>('.kx-p-thread')) n.toggleAttribute('data-far', Number(n.dataset.to) < from);
	};
	return sung(room, {
		build(texts, row) {
			on.ink('#f1eaff');
			const v = row + (room.lap ?? 0);
			zoom = [1, 0.74, 1.12][v % 3];
			world.style.rotate = `${[0, 4, -5, 3][v % 4]}deg`;
			const group = world.appendChild(make('div', ''));
			lines.push(group);
			if (v % 3 === 1) group.dataset.font = 'tulis';
			// Two lines back is out of sight.
			if (lines.length > 3) lines.shift()!.remove();
			const [wide, high] = on.room();
			const step = wide * 0.12;
			x += row ? wide * 0.16 : 0;
			const shuts = SHUT.test(texts.join(' '));
			const spans = texts.map((t, k) => {
				const el = group.appendChild(make('span', ''));
				el.append(...[...t].map((c) => make('b', c)));
				if (room.tl.rows[row][k]?.held) el.dataset.held = '';
				inside(el, [wide * 0.5, high * 0.34]);
				// A wave, stairs or an arch.
				const way = v % 3;
				const top = high * (way === 0 ? Math.sin((v + k) * 1.9) * 0.16
					: way === 1 ? ((k % 4) - 1.5) * 0.11
					: -Math.sin(((k + 0.5) / texts.length) * Math.PI) * 0.22 + 0.1);
				el.style.left = `${x}px`;
				el.style.top = `calc(50% + ${top}px)`;
				el.style.rotate = `${Math.sin((v + k) * 2.7) * 9}deg`;
				// From the end of the word before, lower middle to lower middle.
				const low = top + el.offsetHeight * 0.14;
				if (end) thread(group, end[0], end[1], x - step * 0.08, low, (k % 2 ? -1 : 1) * high * 0.09).dataset.of = String(k);
				end = [x + el.offsetWidth + step * 0.08, low];
				const drawn = DRAWINGS.find(([re]) => re.test(bare(t)));
				if (drawn) {
					const art = group.appendChild(make('i', '', `kx-p-art kx-p-${drawn[1]}`));
					art.innerHTML = `<svg viewBox="0 0 100 60">${drawn[2]}</svg>`;
					art.toggleAttribute('data-shut', shuts);
					art.style.left = `${x + el.offsetWidth / 2}px`;
					art.style.top = `calc(50% + ${top < 0 ? top + high * 0.3 : top - high * 0.3}px)`;
					art.dataset.of = String(k);
				}
				x += el.offsetWidth + step;
				return el;
			});
			look(spans[0]);
			return spans;
		},
		lit(el, k) {
			look(el);
			el.parentElement?.querySelectorAll(`[data-of="${k}"]`).forEach((n) => n.setAttribute('data-on', ''));
			if (calm) return;
			[...el.children].forEach((c, j) => c.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180, delay: j * 45, fill: 'backwards' }));
			for (let k = 0; k < 7; k++) {
				const spark = el.parentElement!.appendChild(make('i', '', 'kx-p-fly'));
				spark.style.left = `${el.offsetLeft + el.offsetWidth * ((k + 0.5) / 7)}px`;
				spark.style.top = `${el.offsetTop}px`;
				const a = k * 2.4;
				spark.animate([{ translate: '0 0', scale: 1, opacity: 1 }, { translate: `${Math.cos(a) * 13}cqmin ${Math.sin(a) * 13}cqmin`, scale: 0.2, opacity: 0 }], { duration: 900 + k * 90, easing: OUT, fill: 'forwards' })
					.finished.then(() => spark.remove(), () => spark.remove());
			}
			if (!el.hasAttribute('data-held')) return;
			const burst = el.parentElement!.appendChild(make('i', '', 'kx-p-burst'));
			burst.style.left = `${el.offsetLeft + el.offsetWidth / 2}px`;
			burst.style.top = `${el.offsetTop}px`;
			burst.animate([{ scale: 0.2, opacity: 1 }, { scale: 2.6, opacity: 0 }], { duration: 900, easing: OUT, fill: 'forwards' })
				.finished.then(() => burst.remove(), () => burst.remove());
		}
	});
}
