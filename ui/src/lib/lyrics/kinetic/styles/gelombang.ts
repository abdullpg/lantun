// Gelombang / Waves (referensi panggung spasial kedalaman): kata aktif super besar di tengah
// depan dengan kata-kata konteks melayang di kedalaman atas/samping (beragam skala, sudut,
// warna aksen harmonis, & DoF blur). Transisi motion blur halus, nol canvas 2D berat.
import { paced, peak } from '../core.ts';
import { OUT, fit, make, spring, type Room, type Scene } from './common.ts';

type Slot = {
	left: number;
	top: number;
	rot: number;
	size: number;
	depth: 1 | 2 | 3;
	accent?: boolean;
};

/** 6 slot spasial seimbang di sekitar panggung atas & samping agar tidak menabrak kata utama tengah. */
const SLOTS: readonly Slot[] = [
	{ left: 19, top: 43, rot: -5, size: 1.0, depth: 1, accent: true },
	{ left: 63, top: 34, rot: 2, size: 0.58, depth: 2 },
	{ left: 23, top: 32, rot: -2, size: 0.48, depth: 2 },
	{ left: 50, top: 28, rot: 0, size: 0.44, depth: 3 },
	{ left: 13, top: 27, rot: -1, size: 0.42, depth: 3 },
	{ left: 58, top: 24, rot: 1, size: 0.36, depth: 3 }
];

const clean = (t: string) => t.replace(/^["“'(]+|[,;:."”')]+$/g, '') || t;

export function gelombang({ host, tl, light, calm }: Room): Scene {
	const sea = host.appendChild(make('div', '', 'kx-sea'));
	sea.appendChild(make('i', '', 'kx-sea-wash'));
	const stage = sea.appendChild(make('div', '', 'kx-sea-stage'));
	const cloud = stage.appendChild(make('div', '', 'kx-sea-cloud'));
	const heroWrap = stage.appendChild(make('div', '', 'kx-sea-hero-wrap'));

	// Flatten daftar kata untuk navigasi konteks (mendukung lirik by-word & by-line).
	const flatWords: { text: string; row: number; n: number }[] = [];
	const rowStart = new Map<number, number>();
	tl.rows.forEach((r, rIdx) => {
		rowStart.set(rIdx, flatWords.length);
		if (tl.timed) {
			r.forEach((w, n) => flatWords.push({ text: clean(w.text), row: rIdx, n }));
		} else {
			const parts = r[0].text.trim().split(/\s+/).filter(Boolean);
			parts.forEach((t, n) => flatWords.push({ text: clean(t), row: rIdx, n }));
		}
	});

	let heroEl: HTMLElement | undefined;
	let curFlat = -1;
	let curRow = -1;
	let rowWordsCount = 0;
	let paceStart = 0;
	let paceMs = 280;
	let clock = 0;
	let satNodes: HTMLElement[] = [];

	const renderAt = (flatIdx: number) => {
		if (flatIdx < 0 || flatIdx >= flatWords.length || flatIdx === curFlat) return heroEl;
		const forward = curFlat >= 0 && flatIdx > curFlat;
		curFlat = flatIdx;
		const item = flatWords[flatIdx];

		// Kata utama sebelumnya keluar lembut dengan motion blur tipis (tanpa merusak huruf).
		const oldHero = heroEl;
		if (oldHero) {
			if (calm) oldHero.remove();
			else {
				oldHero
					.animate(
						[
							{ opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0)' },
							{
								opacity: 0,
								transform: `translate3d(${forward ? '-6cqw' : '6cqw'}, -6cqh, -60px) scale(0.84)`,
								filter: light ? 'none' : 'blur(6px)'
							}
						],
						{ duration: 280, easing: OUT, fill: 'forwards' }
					)
					.finished.then(() => oldHero.remove(), () => oldHero.remove());
			}
		}

		const nextHero = make('span', item.text, 'kx-wave-hero');
		heroWrap.append(nextHero);
		fit(nextHero, host, 0.78);
		if (!calm) {
			nextHero.animate(
				[
					{
						opacity: 0,
						transform: `translate3d(${forward ? '5cqw' : '-5cqw'}, 3cqh, 50px) scale(1.12)`,
						filter: light ? 'none' : 'blur(7px)'
					},
					{ opacity: 1, transform: 'translate3d(0, 0, 0) scale(1)', filter: 'blur(0)' }
				],
				{ duration: 360, easing: spring(), fill: 'both' }
			);
		}
		heroEl = nextHero;

		// Susun kata-kata konteks berikutnya & sekitarnya di kedalaman ruang belakang.
		const neighbors: string[] = [];
		for (let offset = 1; offset <= SLOTS.length; offset++) {
			const pick = flatWords[flatIdx + offset];
			if (pick && pick.text) neighbors.push(pick.text);
		}
		// Tambah kata sebelumnya jika mendekati akhir lagu.
		for (let offset = 1; neighbors.length < SLOTS.length && flatIdx - offset >= 0; offset++) {
			const prev = flatWords[flatIdx - offset];
			if (prev && prev.text) neighbors.push(prev.text);
		}

		const oldSats = satNodes;
		oldSats.forEach((n) => {
			if (calm) n.remove();
			else {
				n.animate([{ opacity: Number(getComputedStyle(n).opacity) || 0.5 }, { opacity: 0, scale: 0.9 }], {
					duration: 240,
					easing: OUT,
					fill: 'forwards'
				}).finished.then(() => n.remove(), () => n.remove());
			}
		});

		const shift = flatIdx % 2;
		satNodes = neighbors.map((text, k) => {
			const slot = SLOTS[k];
			const el = make('span', text, `kx-wave-sat kx-depth-${slot.depth}${slot.accent ? ' kx-accent' : ''}`);
			const mirrorX = shift && k < 3 ? 100 - slot.left : slot.left;
			el.style.left = `${mirrorX}%`;
			el.style.top = `${slot.top}%`;
			el.style.setProperty('--s', String(slot.size));
			el.style.rotate = `${shift ? -slot.rot : slot.rot}deg`;
			cloud.append(el);
			if (!calm) {
				el.animate(
					[
						{ opacity: 0, translate: '-50% -42%', scale: 0.88 },
						{ opacity: 1, translate: '-50% -50%', scale: 1 }
					],
					{ duration: 380, delay: k * 24, easing: OUT, fill: 'backwards' }
				);
			}
			return el;
		});

		return heroEl;
	};

	return {
		show(i) {
			if (i < 0) return undefined;
			const w = tl.words[i];
			if (tl.timed) {
				const base = rowStart.get(w.row) ?? 0;
				return renderAt(base + w.n);
			}
			// Mode line-by-line: mulai dari kata pertama baris, lalu melangkah otomatis di frame().
			if (w.row !== curRow) {
				curRow = w.row;
				const base = rowStart.get(curRow) ?? 0;
				const nextBase = rowStart.get(curRow + 1) ?? flatWords.length;
				rowWordsCount = Math.max(1, nextBase - base);
				paceStart = clock;
				paceMs = Math.max(180, paced(rowWordsCount, Math.max(900, w.end - w.start)));
				// Jika reduced motion, tampilkan kata terkuat di baris itu.
				const pick = calm ? peak(flatWords.slice(base, base + rowWordsCount).map((x) => x.text)) : 0;
				return renderAt(base + pick);
			}
			return heroEl;
		},
		frame(dt, bloom = 0, speed = 1) {
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			clock += sdt;
			if (!calm) {
				// Parallax lembut & napas kedalaman ruang.
				const driftX = Math.sin(clock * 0.45) * 1.1;
				const driftY = Math.cos(clock * 0.32) * 0.6;
				cloud.style.transform = `translate3d(${driftX.toFixed(2)}%, ${driftY.toFixed(2)}%, 0) scale(${(1 + bloom * 0.025).toFixed(4)})`;
			}
			if (!tl.timed && !calm && curRow >= 0 && rowWordsCount > 1) {
				const base = rowStart.get(curRow) ?? 0;
				const stepIdx = Math.min(rowWordsCount - 1, Math.floor(((clock - paceStart) * 1000) / paceMs));
				if (base + stepIdx !== curFlat) renderAt(base + stepIdx);
			}
		},
		destroy() {
			satNodes = [];
			heroEl = undefined;
		}
	};
}