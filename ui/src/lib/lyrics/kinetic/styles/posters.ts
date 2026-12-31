// Four poster looks (`../css/posters.css`): blok, cetak (dengan tali jemuran & bayangan realistis),
// balon, dan angkasa (kamera Spring 4-sumbu mulus anti patah-patah + WebGL hemat GPU).
import { Spring, paced, peak, SMALL } from '../core.ts';
import { sky } from '../../webgl/sky.ts';
import { OUT, arrive, leaveAside, make, step, type Room, type Scene } from './common.ts';

if (typeof document !== 'undefined')
	for (const face of ["900 40px 'Kx Lebar'", "40px 'Kx Poster'", "40px 'Kx Script'", "40px 'Kx Quirk'"]) document.fonts?.load(face);

export type Line = {
	build(texts: string[], row: number): HTMLElement[];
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
				if (!calm)
					el.animate(
						[
							{ opacity: 0, scale: 1.1, filter: 'blur(0.08em)' },
							{ opacity: 1, scale: 1, filter: 'blur(0)' }
						],
						{ duration: 250, delay: tl.timed ? 0 : k * paced(spans.length, w.end - w.start), easing: OUT, fill: 'backwards' }
					);
				line.lit?.(el, k);
			});
			return undefined;
		},
		frame() {}
	};
}

export function sheet({ host }: Room, name: string) {
	const field = host.appendChild(make('div', '', `kx-p kx-p-${name}`));
	const stage = host.closest<HTMLElement>('.kx-stage');
	return {
		field,
		ink: (ink: string) => stage?.style.setProperty('--kx-brat-ink', ink),
		room(): [number, number] {
			const card = host.hasAttribute('data-sheet') && stage?.hasAttribute('data-auto');
			return card ? [field.clientWidth * 0.86, field.clientHeight * 0.8] : [host.clientWidth * 0.8, host.clientHeight * 0.7];
		}
	};
}

const CAMERA = [
	['scale(1)', 'scale(1.04)'],
	['perspective(1100px) rotateY(10deg)', 'perspective(1100px) rotateY(6deg)'],
	['rotate(-2.5deg) scale(1.04)', 'rotate(-1.5deg) scale(1.02)'],
	['perspective(1100px) rotateY(-10deg)', 'perspective(1100px) rotateY(-6deg)'],
	['perspective(1100px) rotateX(9deg)', 'perspective(1100px) rotateX(5deg)']
].map((pair) => pair.map((transform) => ({ transform })));
const moves = new WeakMap<HTMLElement, Animation>();

export function turn({ tl, calm, lap = 0 }: Room, field: HTMLElement, old: HTMLElement | undefined, row: number, cut = false) {
	if (old) {
		try {
			moves.get(old)?.commitStyles();
		} catch {
			// Element sudah lepas sebelum animasi selesai.
		}
		if (!cut) leaveAside(old, calm, '100cqw');
		old.remove();
	}
	const next = field.appendChild(make('div', '', 'kx-p-line'));
	const words = tl.rows[row];
	const ms = Math.max(1400, Math.min(8000, words[words.length - 1].end - words[0].start + 400));
	if (!calm)
		moves.set(
			next,
			next.animate(CAMERA[(row + lap) % CAMERA.length], {
				duration: ms,
				easing: 'cubic-bezier(.37,0,.63,1)',
				iterations: 3,
				direction: 'alternate',
				fill: 'forwards'
			})
		);
	return { next, come: () => old && !cut && arrive(next, calm, '100cqw') };
}

export function inside(el: HTMLElement, [wide, high]: [number, number]) {
	for (let n = 0; n < 5; n++) {
		const over = Math.max(el.scrollWidth / Math.max(1, wide), el.offsetHeight / Math.max(1, high));
		if (over <= 1.01) return;
		el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) / Math.max(1.04, over)}px`;
	}
}
export const bare = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
export const key = peak;

export function lockup(into: HTMLElement, spans: HTMLElement[], k: number, wide: number, high: number) {
	const row = (some: HTMLElement[], target: number, most: number) => {
		const el = into.appendChild(make('i', '', 'kx-lockup'));
		el.append(...some.flatMap((s) => [s, ' ']));
		el.style.fontSize = '100px';
		const size = Math.min(most, (100 * target) / Math.max(1, el.offsetWidth));
		el.style.fontSize = `${size}px`;
		return { el, size, width: el.offsetWidth };
	};
	const chunks = (some: HTMLElement[]) => {
		const out: HTMLElement[][] = [];
		for (let n = 0; n < some.length; ) out.push(some.slice(n, (n += some.length - n === 5 ? 3 : 4)));
		return out;
	};
	into.replaceChildren();
	const big = row([spans[k]], wide, high * 0.5);
	for (const some of chunks(spans.slice(0, k))) into.insertBefore(row(some, big.width * 0.82, big.size * 0.32).el, big.el);
	for (const some of chunks(spans.slice(k + 1))) row(some, big.width * 0.82, big.size * 0.32);
}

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
			const quiet = texts.length > 14;
			next.toggleAttribute('data-quiet', quiet);
			const spans = texts.map((t) => make('span', t));
			if (quiet) {
				next.append(...spans.flatMap((el) => [el, ' ']));
				inside(next, [wide, high]);
			} else {
				const all = texts.join(' ').length;
				const count = texts.length < 3 ? texts.length : Math.min(4, Math.max(2, Math.round(Math.sqrt(all / 5))));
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
				for (const r of rows) {
					r.style.fontSize = '100px';
					r.style.fontSize = `${Math.min((100 * block) / Math.max(1, r.offsetWidth), (high * (shape === 'besar' ? 1.3 : 1)) / Math.max(1.6, rows.length))}px`;
					r.style.rotate = `${(row % 2 ? 1 : -1) * (2 + (row % 3))}deg`;
				}
				const over = next.offsetHeight / Math.max(1, high);
				if (over > 1) for (const r of rows) r.style.fontSize = `${parseFloat(r.style.fontSize) / over}px`;
				if (shape === 'besar')
					for (const r of rows) if (!r.contains(spans[big])) r.style.fontSize = `${parseFloat(r.style.fontSize) * 0.45}px`;
			}
			come();
			return spans;
		}
	});
}

export const THINGS = ['/retro/piringan.webp', '/retro/kaset.webp', '/benda/bebek.webp', '/benda/dadu.webp', '/benda/jepitan.webp', '/benda/kelereng.webp'];
export function thing(into: HTMLElement, n: number, cls: string) {
	const img = into.appendChild(document.createElement('img'));
	img.src = THINGS[n % THINGS.length];
	img.alt = '';
	img.className = `kx-p-thing ${cls}`;
	return img;
}

/** Tali jemuran melengkung natural (kurva catenary) beserta bayangan lembutnya di dinding kertas. */
function clothesline(into: HTMLElement) {
	const ns = 'http://www.w3.org/2000/svg';
	const svg = into.appendChild(document.createElementNS(ns, 'svg'));
	svg.setAttribute('class', 'kx-p-cord');
	svg.setAttribute('viewBox', '0 0 1000 180');
	svg.setAttribute('preserveAspectRatio', 'none');
	const shadow = svg.appendChild(document.createElementNS(ns, 'path'));
	shadow.setAttribute('class', 'kx-p-cord-shadow');
	shadow.setAttribute('d', 'M-20 42 Q500 148 1020 36');
	const rope = svg.appendChild(document.createElementNS(ns, 'path'));
	rope.setAttribute('class', 'kx-p-cord-rope');
	rope.setAttribute('d', 'M-20 26 Q500 124 1020 20');
	return svg;
}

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
				const hang = next.appendChild(make('div', '', 'kx-p-gallery'));
				clothesline(hang);
				const sway = hang.appendChild(make('div', '', 'kx-p-sway-wrap'));
				const frame = sway.appendChild(make('div', '', 'kx-p-frame'));
				frame.appendChild(make('div', '', 'kx-p-photo'));
				frame.appendChild(words);
				const pin = thing(frame, 4, 'kx-p-hang');
				pin.src = '/benda/jepitan.webp';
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
						if (!room.calm)
							copy.animate([{ opacity: 0, scale: 0, filter: 'blur(0.08em)' }, { opacity: 1, scale: 1, filter: 'blur(0)' }], {
								duration: 240,
								delay: k * 48,
								easing: OUT,
								fill: 'backwards'
							});
					}
				}
				inside(words, [mode === 'kerumun' ? wide * 0.62 : wide, high * 0.75]);
			}
			come();
			return spans;
		}
	});
}

export function balon(room: Room): Scene {
	const on = sheet(room, 'balon');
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

const DRAWINGS: readonly [RegExp, string, string][] = [
	[/^(eyes?|see|look(ing)?|mata|lihat|pandang(an)?)$/, 'mata', '<path class="f" d="M4 30Q50-6 96 30Q50 66 4 30Z"/><circle class="i" cx="50" cy="30" r="17"/><circle class="p" cx="50" cy="30" r="7"/>'],
	[/^(moon|night|bulan|malam)$/, 'bulan', '<path class="f" d="M62 4A27 27 0 1 0 62 56A34 34 0 0 1 62 4Z"/>'],
	[/^(love|heart|cinta|hati|sayang)$/, 'hati', '<path class="i" d="M50 55C10 32 14 6 32 6c10 0 16 6 18 12 2-6 8-12 18-12 18 0 22 26-18 49z"/>']
];
const SHUT = /\b(close|shut|tutup|pejam(kan)?|terpejam)\b/i;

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

function thread(into: HTMLElement, [x0, y0]: number[], [cx, cy]: number[], [x1, y1]: number[]) {
	const ns = 'http://www.w3.org/2000/svg';
	const svg = into.appendChild(document.createElementNS(ns, 'svg'));
	svg.setAttribute('class', 'kx-p-thread');
	const put = (tag: string, set: Record<string, string>) => {
		const el = svg.appendChild(document.createElementNS(ns, tag));
		for (const [name, value] of Object.entries(set)) el.setAttribute(name, value);
	};
	put('path', { d: `M${x0} ${y0}Q${cx} ${cy} ${x1} ${y1}` });
	for (const [x, y] of [
		[x0, y0],
		[x1, y1]
	])
		put('circle', { cx: String(x), cy: String(y), r: '3' });
	return svg;
}

/** Angkasa: kamera 4-sumbu berbasis Spring di frame() agar meluncur mulus mengikuti setiap kata
 *  tanpa pernah patah-patah atau restart CSS transition. */
export function angkasa(room: Room): Scene {
	const { calm, tl, light } = room;
	const on = sheet(room, 'angkasa');
	const skybox = !light && !calm ? sky() : null;
	if (skybox) on.field.prepend(skybox.canvas);
	let age = 0;
	const world = on.field.appendChild(make('div', '', 'kx-p-world'));
	let [x, y, heading] = [0, 0, 0];
	let end: [number, number, number] | undefined;
	const lines: HTMLElement[] = [];
	let zoom = 1;
	let started = false;

	// Kamera spring sinematik mulus (critically damped ringan agar mengalir kontinyu antar kata).
	const camX = new Spring(0, 56, 15);
	const camY = new Spring(0, 56, 15);
	const camA = new Spring(0, 48, 14);
	const camS = new Spring(1, 52, 14);

	const places = new WeakMap<HTMLElement, [number, number, number, number]>();
	const applyWorld = (cx: number, cy: number, ca: number, cs: number) => {
		world.style.transform = `translate3d(${(on.field.clientWidth / 2).toFixed(1)}px, ${(on.field.clientHeight / 2).toFixed(1)}px, 0) scale(${cs.toFixed(4)}) rotate(${(-ca).toFixed(4)}rad) translate3d(${(-cx).toFixed(1)}px, ${(-cy).toFixed(1)}px, 0)`;
	};

	const look = (el: HTMLElement) => {
		const [px, py, angle, w] = places.get(el)!;
		const near = Math.min(zoom, (on.room()[0] * 0.88) / Math.max(1, w));
		const back = tl.timed ? Math.min((on.room()[0] * 0.13) / near, w * 0.5) : 0;
		const fx = px - Math.cos(angle) * back;
		const fy = py - Math.sin(angle) * back;
		if (!started || calm) {
			started = true;
			camX.set(fx);
			camY.set(fy);
			camA.set(angle);
			camS.set(near);
			applyWorld(fx, fy, angle, near);
			return;
		}
		camX.aim(fx);
		camY.aim(fy);
		camA.aim(angle);
		camS.aim(near);
	};

	let now: HTMLElement | undefined;
	const inner = sung(room, {
		build(texts, row) {
			on.ink('#f1eaff');
			const v = row + (room.lap ?? 0);
			zoom = [1, 0.82, 1.12][v % 3];
			const group = world.appendChild(make('div', ''));
			lines.push(group);
			if (v % 3 === 1) group.dataset.font = 'tulis';
			if (lines.length > 3) lines.shift()!.remove();
			lines.forEach((line, k) => (line.dataset.age = String(lines.length - 1 - k)));
			const [wide, high] = on.room();
			const gap = wide * 0.09;
			const bend = tl.timed ? ((v >> 1) % 2 ? -1.45 : 1.45) / Math.max(4, texts.length) : 0;
			const shuts = SHUT.test(texts.join(' '));
			const from = [x, y];
			const big = key(texts, tl.timed ? tl.rows[row] : undefined);
			const spans = texts.map((t, k) => {
				const el = group.appendChild(make('span', ''));
				el.append(...[...t].map((c) => make('b', c)));
				const size = texts.length < 3 ? 1 : k === big ? 1.65 : SMALL.test(bare(t)) ? 0.64 : 0.88;
				el.style.setProperty('--s', String(size));
				inside(el, [wide * 0.75, high * 0.5]);
				const w = el.offsetWidth;
				const [ux, uy] = [Math.cos(heading), Math.sin(heading)];
				const [cx, cy] = [x + (ux * w) / 2, y + (uy * w) / 2];
				el.style.rotate = `${heading}rad`;
				places.set(el, [cx, cy, heading, w]);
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
			for (let m = 0; m < 8; m++) {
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
			[...el.children].forEach((c, j) =>
				c.animate([{ opacity: 0, filter: 'blur(0.06em)' }, { opacity: 1, filter: 'blur(0)' }], {
					duration: 170,
					delay: j * 38,
					fill: 'backwards'
				})
			);
		}
	});
	return {
		show(i) {
			inner.show(i);
			return i < 0 ? undefined : now;
		},
		frame(dt, bloom = 0, speed = 1) {
			inner.frame(dt);
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			age += sdt;
			const cx = step(camX, dt, calm);
			const cy = step(camY, dt, calm);
			const ca = step(camA, dt, calm);
			const cs = step(camS, dt, calm);
			if (started) applyWorld(cx, cy, ca, cs);
			if (!calm) on.field.style.transform = `translate3d(${(Math.sin(age * 0.65) * 0.35).toFixed(2)}cqw, 0, 0)`;
			if (skybox && !skybox.lost()) skybox.draw(cx * 0.015 + age * 0.008, ca, sdt, bloom);
		},
		destroy() {
			if (skybox && skybox.canvas.parentElement === on.field) skybox.canvas.remove();
		}
	};
}