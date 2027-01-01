// Four poster looks (`../css/posters.css`): a stacked block, a printed sheet, pastel balloons and a
// night the camera travels across. A line is never swapped where it stands: the old one is carried
// off as the new one comes, and nothing moves up or down.
import { paced, peak, SMALL } from '../core.ts';
import { sky } from '../../webgl/sky.ts';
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
					el.animate([{ opacity: 0, scale: 1.12, filter: 'blur(0.1em)' }, { opacity: 1, scale: 1, filter: 'blur(0)' }],
						{ duration: 260, delay: tl.timed ? 0 : k * paced(spans.length, w.end - w.start), easing: OUT, fill: 'backwards' });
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
		room: (): [number, number] => [host.clientWidth * 0.8, host.clientHeight * 0.7]
	};
}
/** Where each line is shot from. The angle is what changes between lines; within one the camera
 *  only eases a few degrees. */
const CAMERA = [
	['scale(1)', 'scale(1.04)'],
	['perspective(1100px) rotateY(11deg)', 'perspective(1100px) rotateY(7deg)'],
	['rotate(-3deg) scale(1.05)', 'rotate(-2deg) scale(1.02)'],
	['perspective(1100px) rotateY(-11deg)', 'perspective(1100px) rotateY(-7deg)'],
	['perspective(1100px) rotateX(11deg)', 'perspective(1100px) rotateX(6deg)']
].map((pair) => pair.map((transform) => ({ transform })));
const moves = new WeakMap<HTMLElement, Animation>();
/** The old line slides off as the new one slides in. Where the field changes colour with the new
 *  line (`cut`), the old one is dropped instead: sliding over it, it would vanish into it. */
export function turn({ tl, calm, lap = 0 }: Room, field: HTMLElement, old: HTMLElement | undefined, row: number, cut = false) {
	if (old) {
		// The copy left behind starts where the camera had got to.
		moves.get(old)?.commitStyles();
		if (!cut) leaveAside(old, calm, '100cqw');
		old.remove();
	}
	const next = field.appendChild(make('div', '', 'kx-p-line'));
	const words = tl.rows[row];
	const ms = Math.max(1400, Math.min(8000, words[words.length - 1].end - words[0].start + 400));
	// Out, back and out again: held over a long note or a silence, the shot does not freeze.
	if (!calm) moves.set(next, next.animate(CAMERA[(row + lap) % CAMERA.length], { duration: ms, easing: 'cubic-bezier(.37,0,.63,1)', iterations: 3, direction: 'alternate', fill: 'forwards' }));
	return { next, come: () => old && !cut && arrive(next, calm, '100cqw') };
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
export const key = peak;

/** The word that carries the line huge in the middle, what comes before it small above and the rest
 *  small below. Every row is measured and set to a width, which CSS cannot do. */
export function lockup(into: HTMLElement, spans: HTMLElement[], k: number, wide: number, high: number) {
	const row = (some: HTMLElement[], target: number, most: number) => {
		const el = into.appendChild(make('i', '', 'kx-lockup'));
		el.append(...some.flatMap((s) => [s, ' ']));
		el.style.fontSize = '100px';
		const size = Math.min(most, (100 * target) / Math.max(1, el.offsetWidth));
		el.style.fontSize = `${size}px`;
		return { el, size, width: el.offsetWidth };
	};
	// Four to a row, and never one word left over on a row of its own under them.
	const chunks = (some: HTMLElement[]) => {
		const out: HTMLElement[][] = [];
		for (let n = 0; n < some.length; ) out.push(some.slice(n, (n += some.length - n === 5 ? 3 : 4)));
		return out;
	};
	into.replaceChildren();
	// The big one first, to know how wide the small ones may be; the rest go round it.
	const big = row([spans[k]], wide, high * 0.5);
	for (const some of chunks(spans.slice(0, k))) into.insertBefore(row(some, big.width * 0.82, big.size * 0.32).el, big.el);
	for (const some of chunks(spans.slice(k + 1))) row(some, big.width * 0.82, big.size * 0.32);
}

/** Wide capitals stacked into one block, every row as wide as the others. */
export function blok(room: Room): Scene {
	const on = sheet(room, 'blok');
	let line: HTMLElement | undefined;
	return sung(room, {
		build(texts, row) {
			const flip = Math.floor(row / 4) % 2 === 1;
			const { next, come } = turn(room, on.field, line, row, on.field.hasAttribute('data-flip') !== flip);
			line = next;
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
					// Every row of a line at the same angle: tipped against each other they ran together.
					r.style.rotate = `${(row % 2 ? 1 : -1) * (2 + (row % 3))}deg`;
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

/** Photographs of small things (CC0, THIRD-PARTY-NOTICES.md) rather than drawn shapes. Six, so the
 *  four places of `bentuk` never hold the same thing twice in one picture. */
export const THINGS = ['/retro/piringan.webp', '/retro/kaset.webp', '/benda/bebek.webp', '/benda/dadu.webp', '/benda/jepitan.webp', '/benda/kelereng.webp'];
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
				thing(frame, 0, 'kx-p-hang').src = '/benda/jepitan.webp';
			} else {
				next.appendChild(words);
				if (mode === 'kerumun') {
					const ring = next.appendChild(make('div', '', 'kx-p-swarm'));
					const word = texts[again ? said.indexOf(again) : big].replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, '');
					for (let k = 0; k < 14; k++) {
						const copy = ring.appendChild(make('i', word));
						const a = (k / 14) * Math.PI * 2;
						const far = k % 2 ? 1 : 0.78;
						copy.style.left = `${50 + Math.cos(a) * 40 * far}%`;
						copy.style.top = `${50 + Math.sin(a) * 40 * far}%`;
						copy.style.fontSize = `${2 + ((k * 7) % 5)}cqmin`;
						copy.style.rotate = `${((k * 37) % 60) - 30}deg`;
						if (!room.calm) copy.animate([{ opacity: 0, scale: 0, filter: 'blur(0.1em)' }, { opacity: 1, scale: 1, filter: 'blur(0)' }], { duration: 240, delay: k * 55, easing: OUT, fill: 'backwards' });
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
	// Loose petals blown across the pastel field: real cut-outs, drifting, never nailed down.
	const drift = on.field.appendChild(make('div', '', 'kx-p-drift'));
	for (let k = 0; k < 4; k++) {
		const p = drift.appendChild(make('i', '', 'kx-p-confetti'));
		p.style.cssText = `--n:${k};top:${12 + ((k * 23) % 64)}cqh;background-image:url('/bunga/kelopak-${(k % 3) + 1}.webp')`;
	}
	let line: HTMLElement | undefined;
	return sung(room, {
		build(texts, row) {
			const { next, come } = turn(room, on.field, line, row, true);
			line = next;
			on.field.toggleAttribute('data-flip', row % 2 === 1);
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

/** More words carry a sign, drawn in the same ink as the eye/moon/heart above (silhouette `f`,
 *  inner accent `i`, dark detail `p`) so they read as laid on the sky with the lettering, not as
 *  pasted-on colour emoji. Same 100x60 box, hung beside the word on the way. */
const SIGNS: readonly [RegExp, string, string][] = [
	[/^(fire|flame|burn|api|membakar)$/, 'api', '<path class="f" d="M50 4C62 16 74 26 74 40a24 24 0 0 1-48 0C26 26 38 16 50 4Z"/><path class="i" d="M50 24c7 8 12 12 12 19a12 12 0 0 1-24 0c0-7 5-11 12-19Z"/><circle class="p" cx="50" cy="44" r="5"/>'],
	[/^(stars?|bintang)$/, 'bintang', '<path class="f" d="M50 2l9 20h21L63 35l6 21-19-12-19 12 6-21L20 22h21Z"/><circle class="i" cx="50" cy="30" r="8"/><circle class="p" cx="50" cy="30" r="3"/>'],
	[/^(clouds?|awan|sky|langit)$/, 'awan', '<path class="f" d="M26 46a12 12 0 0 1 0-24 16 16 0 0 1 31-5 12 12 0 0 1 17 11 9 9 0 0 1-1 18Z"/><path class="i" d="M34 40a8 8 0 0 1 14-5 8 8 0 0 1 13 5Z"/>'],
	[/^(rain|hujan)$/, 'hujan', '<path class="f" d="M26 34a11 11 0 0 1 0-22 15 15 0 0 1 29-5 11 11 0 0 1 16 10 8 8 0 0 1-1 17Z"/><path class="i" d="M30 42h4l-3 12h-4ZM48 42h4l-3 12h-4ZM66 42h4l-3 12h-4Z"/>'],
	[/^(sea|ocean|waves?|ombak|laut)$/, 'ombak', '<path class="f" d="M8 44c10-18 26-26 40-22 12 4 16 14 12 22 8-2 14-8 16-16 6 10 4 22-6 28H14Z"/><circle class="i" cx="46" cy="34" r="7"/>'],
	[/^(home|house|rumah|world|dunia|stay|tinggal)$/, 'rumah', '<path class="f" d="M50 6L88 34H76v20H24V34H12Z"/><rect class="i" x="42" y="36" width="16" height="18"/><circle class="p" cx="50" cy="26" r="4"/>'],
	[/^(car|mobil)$/, 'mobil', '<path class="f" d="M14 38l8-14h44l12 14h8v10h-8a8 8 0 0 1-16 0H38a8 8 0 0 1-16 0h-8Z"/><circle class="p" cx="30" cy="46" r="6"/><circle class="p" cx="70" cy="46" r="6"/><rect class="i" x="30" y="26" width="16" height="8"/><rect class="i" x="52" y="26" width="16" height="8"/>'],
	[/^(plane|pesawat|terbang|fly|gone|pergi|leave)$/, 'pesawat', '<path class="f" d="M10 34l70-16 12 6-40 12-8 16-8-2 4-14-24 6Z"/><circle class="i" cx="60" cy="26" r="3"/>'],
	[/^(coffee|kopi)$/, 'kopi', '<path class="f" d="M24 26h44v14a20 20 0 0 1-40 0Z"/><path class="f" d="M68 28h8a8 8 0 0 1 0 16h-8v-6h6a3 3 0 0 0 0-6h-6Z"/><path class="i" d="M36 6c4 4-4 8 0 14h-4c-4-6 4-10 0-14ZM50 6c4 4-4 8 0 14h-4c-4-6 4-10 0-14Z"/>'],
	[/^(letter|surat)$/, 'surat', '<rect class="f" x="14" y="14" width="72" height="36" rx="4"/><path class="i" d="M14 16l36 22 36-22v6L50 44 14 22Z"/><circle class="p" cx="50" cy="34" r="4"/>'],
	[/^(key|kunci)$/, 'kunci', '<circle class="f" cx="32" cy="30" r="16"/><circle class="p" cx="32" cy="30" r="7"/><path class="f" d="M46 26h40v8h-8v8h-8v-8H46Z"/>'],
	[/^(crown|mahkota)$/, 'mahkota', '<path class="f" d="M18 44L14 18l18 12L50 12l18 18 18-12-4 26Z"/><circle class="i" cx="32" cy="38" r="4"/><circle class="i" cx="50" cy="38" r="4"/><circle class="i" cx="68" cy="38" r="4"/>'],
	[/^(music|nada|lagu|song)$/, 'nada', '<path class="f" d="M36 46V14l40-8v32h-6V16l-28 6v24Z"/><circle class="f" cx="30" cy="46" r="8"/><circle class="f" cx="70" cy="38" r="8"/><circle class="i" cx="30" cy="46" r="3"/><circle class="i" cx="70" cy="38" r="3"/>'],
	[/^(smile|senyum)$/, 'senyum', '<circle class="f" cx="50" cy="30" r="26"/><circle class="p" cx="40" cy="24" r="4"/><circle class="p" cx="60" cy="24" r="4"/><path class="p" d="M36 36q14 12 28 0-6 10-14 10t-14-10Z"/>'],
	[/^(cry|tangis|tears?)$/, 'tangis', '<circle class="f" cx="50" cy="30" r="26"/><circle class="p" cx="40" cy="24" r="4"/><circle class="p" cx="60" cy="24" r="4"/><path class="p" d="M38 44q12-10 24 0-6-6-12-6t-12 6Z"/><path class="i" d="M40 30c4 6 4 10 0 14-4-4-4-8 0-14Z"/>'],
	[/^(sleep|tidur|dream|mimpi)$/, 'tidur', '<path class="f" d="M18 30q14 12 28 0-6 12-14 12t-14-12Z"/><path class="i" d="M60 12h16l-16 14h16v6H56l16-14H56Z"/>'],
	[/^(think|pikir|mind|pikiran)$/, 'pikir', '<path class="f" d="M30 34a10 10 0 0 1 0-20 13 13 0 0 1 25-4 10 10 0 0 1 14 9 8 8 0 0 1-1 15Z"/><circle class="f" cx="40" cy="44" r="5"/><circle class="f" cx="30" cy="52" r="3"/>'],
	[/^(lightning|petir)$/, 'petir', '<path class="f" d="M56 2L28 34h16L38 58 72 26H54Z"/><path class="i" d="M52 10L38 28h10Z"/>'],
	[/^(snow|salju)$/, 'salju', '<path class="f" d="M48 2h4v20l17-10 2 4-17 10 17 10-2 4-17-10v20h-4V44L31 54l-2-4 17-10-17-10 2-4 17 10Z"/><circle class="i" cx="50" cy="30" r="5"/>'],
	[/^(leaf|daun)$/, 'daun', '<path class="f" d="M78 8C40 10 18 30 20 52c22 2 44-16 58-44Z"/><path class="i" d="M24 48C40 34 56 24 70 16c-12 16-28 28-46 32Z"/>'],
	[/^(rose|mawar|flowers?|bunga|tulip)$/, 'mawar', '<path class="f" d="M50 8a20 20 0 0 1 20 20c0 14-10 24-20 24S30 42 30 28A20 20 0 0 1 50 8Z"/><path class="i" d="M50 18a10 10 0 0 1 10 10c0 8-5 14-10 14s-10-6-10-14a10 10 0 0 1 10-10Z"/><circle class="p" cx="50" cy="30" r="4"/>'],
	[/^(sun|matahari|day|hari)$/, 'matahari', '<circle class="f" cx="50" cy="30" r="14"/><path class="f" d="M50 2l4 10h-8ZM50 58l4-10h-8ZM2 30l10-4v8ZM98 30l-10-4v8ZM16 10l10 4-6 6ZM84 10l-4 10-6-6ZM16 50l10-4-6-6ZM84 50l-4-10-6 6Z"/><circle class="i" cx="50" cy="30" r="7"/>'],
	[/^(ghost|hantu)$/, 'hantu', '<path class="f" d="M50 6a24 24 0 0 1 24 24v24l-8-6-8 6-8-6-8 6-8-6-8 6V30A24 24 0 0 1 50 6Z"/><circle class="p" cx="42" cy="28" r="4"/><circle class="p" cx="58" cy="28" r="4"/>'],
	[/^(broken|patah)$/, 'patah', '<path class="f" d="M50 55C10 32 14 6 32 6c10 0 16 6 18 12 2-6 8-12 18-12 18 0 22 26-18 49z"/><path class="p" d="M50 18l-6 10 8 8-6 10 4 9h-2l-6-9 6-10-8-8 6-10Z"/>'],
	[/^(party|pesta)$/, 'pesta', '<path class="f" d="M20 54L34 18l22 22Z"/><circle class="i" cx="66" cy="16" r="4"/><circle class="i" cx="78" cy="30" r="3"/><circle class="i" cx="60" cy="8" r="3"/><path class="i" d="M70 44l8-4 2 4-8 4Z"/>'],
	[/^(kiss|cium)$/, 'cium', '<path class="f" d="M50 22c6-8 18-8 22 0 4 8-4 16-22 26-18-10-26-18-22-26 4-8 16-8 22 0Z"/><path class="i" d="M50 30c4-4 10-4 12 0-4 6-8 8-12 10-4-2-8-4-12-10 2-4 8-4 12 0Z"/>'],
	[/^(mic|mikrofon)$/, 'mikrofon', '<rect class="f" x="40" y="6" width="20" height="30" rx="10"/><path class="f" d="M32 28a18 18 0 0 0 36 0h6a24 24 0 0 1-21 24v6h-6v-6a24 24 0 0 1-21-24Z"/><path class="i" d="M44 12h12v3H44ZM44 19h12v3H44ZM44 26h12v3H44Z"/>'],
	[/^(phone|ponsel|telepon)$/, 'ponsel', '<rect class="f" x="34" y="4" width="32" height="52" rx="6"/><rect class="i" x="39" y="10" width="22" height="34"/><circle class="p" cx="50" cy="50" r="3"/>'],
	[/^(alarm|time|waktu)$/, 'alarm', '<circle class="f" cx="50" cy="32" r="22"/><circle class="i" cx="50" cy="32" r="16"/><path class="p" d="M48 20h4v12l8 6-3 3-9-7Z"/><path class="f" d="M28 8l-8 8 4 4 8-8ZM72 8l8 8-4 4-8-8Z"/>'],
	[/^(spark|kilau|shine|light|cahaya)$/, 'kilau', '<path class="f" d="M50 2l6 22 22 6-22 6-6 22-6-22-22-6 22-6Z"/><circle class="i" cx="50" cy="30" r="5"/>'],
	[/^(dark|gelap)$/, 'bulan', '<path class="f" d="M62 4A27 27 0 1 0 62 56A34 34 0 0 1 62 4Z"/>']
];

/** A dashed curve of light from where one word ends to where the next begins, a bright point at
 *  each end. Coordinates are px from the world's left edge and middle line. */
function thread(into: HTMLElement, [x0, y0]: number[], [cx, cy]: number[], [x1, y1]: number[]) {
	const ns = 'http://www.w3.org/2000/svg';
	const svg = into.appendChild(document.createElementNS(ns, 'svg'));
	svg.setAttribute('class', 'kx-p-thread');
	const put = (tag: string, set: Record<string, string>) => {
		const el = svg.appendChild(document.createElementNS(ns, tag));
		for (const [name, value] of Object.entries(set)) el.setAttribute(name, value);
	};
	put('path', { d: `M${x0} ${y0}Q${cx} ${cy} ${x1} ${y1}` });
	for (const [x, y] of [[x0, y0], [x1, y1]]) put('circle', { cx: String(x), cy: String(y), r: '3' });
	return svg;
}

/** White serif on a black sky: the words stand along one long curving way, a dashed thread from
 *  each to the next, and the camera travels it, turning so the sung word is level. */
export function angkasa(room: Room): Scene {
	const { calm, tl, light } = room;
	const on = sheet(room, 'angkasa');
	// A touch of WebGL: the star field behind the words, parallaxed by the camera. One shared canvas;
	// where it is refused (or light/calm) the CSS night stands and nothing else changes.
	const skybox = !light && !calm ? sky() : null;
	if (skybox) on.field.prepend(skybox.canvas);
	let age = 0;
	let camAt: [number, number, number] = [0, 0, 0];
	const world = on.field.appendChild(make('div', '', 'kx-p-world'));
	/** Where the next word starts, in px, and the way the path is heading there, in radians. */
	let [x, y, heading] = [0, 0, 0];
	/** Where the thread left off and which way it was going: it runs on from line to line. */
	let end: [number, number, number] | undefined;
	const lines: HTMLElement[] = [];
	/** A wide shot, a close one, a plain one, by line. */
	let zoom = 1;
	let started = false;
	/** What the camera frames for each word: [x, y, heading, width]. */
	const places = new WeakMap<HTMLElement, [number, number, number, number]>();
	/** The way the path was heading where each word's line began. */
	const starts = new WeakMap<HTMLElement, number>();
	const look = (el: HTMLElement) => {
		const [px, py, angle, w] = places.get(el)!;
		// The camera takes most of the bend, not all of it: turned fully with each word, a curving
		// line read as a straight one.
		const begun = starts.get(el)!;
		const turn = begun + (angle - begun) * 0.7;
		const near = Math.min(zoom, (on.room()[0] * 0.9) / Math.max(1, w));
		// Aimed a little behind the word, so the way it came stays in the picture.
		const back = tl.timed ? Math.min((on.room()[0] * 0.13) / near, w * 0.5) : 0;
		const [fx, fy] = [px - Math.cos(angle) * back, py - Math.sin(angle) * back];
		camAt = [fx, fy, turn];
		world.style.transform = `translate(${on.field.clientWidth / 2}px, ${on.field.clientHeight / 2}px) scale(${near}) rotate(${-turn}rad) translate(${-fx}px, ${-fy}px)`;
		if (started) return;
		// The first shot is simply there: nothing to travel from.
		started = true;
		world.style.transition = 'none';
		void world.offsetWidth;
		world.style.transition = '';
	};
	let now: HTMLElement | undefined;
	const inner = sung(room, {
		build(texts, row) {
			on.ink('#f1eaff');
			const v = row + (room.lap ?? 0);
			zoom = [1, 0.8, 1.14][v % 3];
			const group = world.appendChild(make('div', ''));
			lines.push(group);
			if (v % 3 === 1) group.dataset.font = 'tulis';
			// Two lines back is out of sight.
			if (lines.length > 3) lines.shift()!.remove();
			lines.forEach((line, k) => (line.dataset.age = String(lines.length - 1 - k)));
			const [wide, high] = on.room();
			const gap = wide * 0.09;
			// The way bends one way for two lines, then the other: arcs, never a knot. A line lit all at
			// once runs straight, so it can be read whole.
			const bend = tl.timed ? ((v >> 1) % 2 ? -1.6 : 1.6) / Math.max(4, texts.length) : 0;
			const shuts = SHUT.test(texts.join(' '));
			const from = [x, y];
			const began = heading;
			const big = key(texts, tl.timed ? tl.rows[row] : undefined);
			const spans = texts.map((t, k) => {
				const el = group.appendChild(make('span', ''));
				el.append(...[...t].map((c) => make('b', c)));
				// The word that carries the line stands large, the little ones small.
				const size = texts.length < 3 ? 1 : k === big ? 1.7 : SMALL.test(bare(t)) ? 0.62 : 0.86;
				el.style.setProperty('--s', String(size));
				inside(el, [wide * 0.75, high * 0.5]);
				const w = el.offsetWidth;
				const [ux, uy] = [Math.cos(heading), Math.sin(heading)];
				const [cx, cy] = [x + (ux * w) / 2, y + (uy * w) / 2];
				el.style.left = `${cx}px`;
				el.style.top = `${cy}px`;
				el.style.rotate = `${heading}rad`;
				places.set(el, [cx, cy, heading, w]);
				starts.set(el, began);
				// The thread meets every word at one height off the way; a big word stands up from it.
				const unit = el.offsetHeight / size;
				const low = unit * 0.14;
				const lift = (size - 1) * unit * 0.2;
				el.style.left = `${cx + uy * lift}px`;
				el.style.top = `${cy - ux * lift}px`;
				const at = (along: number) => [cx + ux * along - uy * low, cy + uy * along + ux * low];
				if (end) {
					const to = at(-w / 2 - gap * 0.14);
					const half = Math.hypot(to[0] - end[0], to[1] - end[1]) / 2;
					thread(group, end, [end[0] + Math.cos(end[2]) * half, end[1] + Math.sin(end[2]) * half], to).dataset.of = String(k);
				}
				const [ex, ey] = at(w / 2 + gap * 0.14);
				end = [ex, ey, heading];
				const drawn = DRAWINGS.find(([re]) => re.test(bare(t))) ?? SIGNS.find(([re]) => re.test(bare(t)));
				if (drawn) {
					const art = group.appendChild(make('i', '', `kx-p-art kx-p-${drawn[1]}`));
					art.innerHTML = `<svg viewBox="0 0 100 60">${drawn[2]}</svg>`;
					art.toggleAttribute('data-shut', shuts);
					art.style.left = `${cx + uy * high * 0.3}px`;
					art.style.top = `${cy - ux * high * 0.3}px`;
					art.style.rotate = `${heading}rad`;
					art.dataset.of = String(k);
				}
				x = cx + ux * (w / 2 + gap);
				y = cy + uy * (w / 2 + gap);
				heading += bend;
				return el;
			});
			// Dust hanging round the way. It stands in the same space as the words, so it passes by as
			// the camera travels.
			for (let m = 0; m < 9; m++) {
				const some = (n: number) => Math.abs(Math.sin((v + 1) * 91.7 + m * 37.3 + n * 11.1) * 4375.85) % 1;
				const mote = group.appendChild(make('i', '', 'kx-p-mote'));
				const along = some(1);
				mote.style.left = `${from[0] + (x - from[0]) * along + (some(4) - 0.5) * wide * 0.3}px`;
				mote.style.top = `${from[1] + (y - from[1]) * along + (some(2) - 0.5) * high * 1.3}px`;
				mote.style.width = `${0.5 + some(3) * 1.1}cqmin`;
			}
			if (!tl.timed && spans.length) {
				const [ax, ay] = places.get(spans[0])!;
				const [bx, by, angle, last] = places.get(spans[spans.length - 1])!;
				const whole = bx - ax + places.get(spans[0])![3] / 2 + last / 2;
				const mid: [number, number, number, number] = [(ax - places.get(spans[0])![3] / 2 + bx + last / 2) / 2, (ay + by) / 2, angle, whole];
				for (const el of spans) places.set(el, mid);
			}
			look(spans[0]);
			return spans;
		},
		lit(el, k) {
			now = el;
			look(el);
			el.parentElement?.querySelectorAll(`[data-of="${k}"]`).forEach((n) => n.setAttribute('data-on', ''));
			if (calm) return;
			[...el.children].forEach((c, j) => c.animate([{ opacity: 0, filter: 'blur(0.08em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 180, delay: j * 45, fill: 'backwards' }));
		}
	});
	return {
		show(i) {
			inner.show(i);
			// The stage marks this word so the chorus bloom and the camera know where to look.
			return i < 0 ? undefined : now;
		},
		frame(dt) {
			inner.frame(dt);
			age += dt;
			// Handheld sideways only (the camera never bobs words up/down): a breath so the sky is alive.
			if (!calm) on.field.style.transform = `translateX(${Math.sin(age * 0.7) * 0.4}cqw)`;
			if (skybox && !skybox.lost()) skybox.draw(camAt[0] * 0.02 + age * 0.01, camAt[2], dt);
		}
	};
}
