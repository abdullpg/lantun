// Sinema (referensi editorial sinematik): sampul lagu penuh di sisi kanan yang menyatu lewat
// gradasi halus ke warna foto di sisi kiri, dengan kolom lirik bergulir mulus (baris lewat,
// baris aktif besar kata-per-kata, dan 2 baris berikutnya). Mendukung lirik by-word & by-line.
import { Spring, paced, sectionsOf } from '../core.ts';
import { make, step, type Room, type Scene } from './common.ts';

type RowView = {
	el: HTMLElement;
	spans: HTMLElement[];
	paced: boolean;
};

export function sinema({ host, tl, calm }: Room): Scene {
	const film = host.appendChild(make('div', '', 'kx-film'));
	const shot = film.appendChild(make('i', '', 'kx-shot'));
	const artWrap = film.appendChild(make('div', '', 'kx-cinema-art'));
	const artImg = artWrap.appendChild(make('i', '', 'kx-cinema-photo'));
	film.appendChild(make('i', '', 'kx-cinema-scrim'));

	const stage = film.appendChild(make('div', '', 'kx-cinema-ui'));
	const col = stage.appendChild(make('div', '', 'kx-cinema-col'));
	const track = col.appendChild(make('div', '', 'kx-cinema-track'));

	// Windowed DOM: hanya merender baris di sekitar baris aktif agar ringan & selalu sinkron.
	const views = new Map<number, RowView>();
	const scroll = new Spring(0, 120, 21);
	let activeRow = -1;
	let activeWord = -1;
	let part = -1;
	let age = 0;
	let clock = 0;
	let paceLineStart = 0;
	let paceStepMs = 240;
	let first = true;

	const buildRow = (r: number): RowView => {
		const el = make('p', '', 'kx-cinema-row');
		el.dataset.row = String(r);
		const texts = tl.timed ? tl.rows[r].map((w) => w.text) : tl.rows[r][0].text.trim().split(/\s+/);
		const spans = texts.map((t) => make('span', t));
		el.append(...spans.flatMap((s) => [s, ' ']));
		return { el, spans, paced: !tl.timed };
	};

	const syncWindow = (centerRow: number) => {
		const from = Math.max(0, centerRow - 2);
		const to = Math.min(tl.rows.length - 1, centerRow + 3);
		for (const [r, v] of views) {
			if (r < from || r > to) {
				v.el.remove();
				views.delete(r);
			}
		}
		for (let r = from; r <= to; r++) {
			let v = views.get(r);
			if (!v) {
				v = buildRow(r);
				views.set(r, v);
				// Sisipkan dalam urutan baris yang benar.
				const after = [...views.entries()]
					.filter(([k]) => k > r)
					.sort((a, b) => a[0] - b[0])[0]?.[1].el;
				if (after) track.insertBefore(v.el, after);
				else track.append(v.el);
			}
			const rel = r - centerRow;
			v.el.dataset.rel = rel < -1 ? 'far-past' : rel === -1 ? 'past' : rel === 0 ? 'now' : rel === 1 ? 'next' : 'far-next';
		}
	};

	const aimTrack = (centerRow: number, snap: boolean) => {
		const cur = views.get(centerRow)?.el;
		if (!cur) return;
		// Posisikan baris aktif tepat di pusat optik vertikal (46% tinggi panggung).
		const target = -(cur.offsetTop + cur.offsetHeight * 0.5);
		scroll.follow(target, Math.max(300, host.clientHeight * 0.9), 0, snap || calm);
	};

	return {
		show(i) {
			const safe = Math.max(0, i);
			const w = tl.words[safe];
			const rowChanged = w.row !== activeRow;
			if (rowChanged) {
				const jumped = activeRow >= 0 && Math.abs(w.row - activeRow) > 2;
				activeRow = w.row;
				const nextPart = sectionsOf(tl)[activeRow];
				if (nextPart !== part) {
					part = nextPart;
					// Berganti suasana subtle per section tanpa memotong gambar.
					film.dataset.mood = String(part % 2);
				}
				syncWindow(activeRow);
				// Baca posisi setelah class data-rel aktif agar ukuran baris aktif terukur akurat.
				void track.offsetHeight;
				aimTrack(activeRow, first || jumped);
				first = false;

				if (!tl.timed) {
					paceLineStart = clock;
					const line = tl.rows[activeRow][0];
					const v = views.get(activeRow);
					paceStepMs = paced(v?.spans.length ?? 1, Math.max(800, line.end - line.start));
				}
			}
			activeWord = i;
			const curView = views.get(activeRow);
			if (!curView) return undefined;

			// Tandai baris lewat sudah terisi, baris mendatang redup.
			for (const [r, v] of views) {
				if (r < activeRow) {
					for (const s of v.spans) s.classList.add('kx-hit');
				} else if (r > activeRow) {
					for (const s of v.spans) s.classList.remove('kx-hit');
				}
			}

			if (tl.timed) {
				curView.spans.forEach((el, k) => {
					const hit = i >= 0 && k <= w.n;
					el.classList.toggle('kx-hit', hit);
				});
				return i >= 0 ? curView.spans[Math.min(w.n, curView.spans.length - 1)] : undefined;
			}

			// Mode line-by-line: kata pertama langsung menyala, sisanya menyapu halus di frame().
			curView.spans.forEach((el, k) => el.classList.toggle('kx-hit', i >= 0 && (calm || k === 0)));
			return i >= 0 ? curView.spans[0] : undefined;
		},
		frame(dt, bloom = 0, speed = 1) {
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			clock += sdt;
			if (!calm) {
				age += sdt;
				const breathe = 1.04 + 0.035 * (1 - Math.cos(age * 0.14));
				shot.style.scale = String(breathe + bloom * 0.015);
				artImg.style.transform = `scale(${(1.03 + 0.03 * Math.sin(age * 0.18)).toFixed(4)}) translate3d(${(Math.sin(age * 0.11) * -0.8).toFixed(2)}%, 0, 0)`;
			}
			// Sapuan kata halus untuk lirik line-synced.
			if (!tl.timed && !calm && activeRow >= 0 && activeWord >= 0) {
				const curView = views.get(activeRow);
				if (curView) {
					const elapsedMs = (clock - paceLineStart) * 1000;
					const upto = Math.min(curView.spans.length - 1, Math.floor(elapsedMs / Math.max(60, paceStepMs)));
					for (let k = 0; k < curView.spans.length; k++) {
						curView.spans[k].classList.toggle('kx-hit', k <= upto);
					}
				}
			}
			track.style.transform = `translate3d(0, ${step(scroll, dt, calm).toFixed(2)}px, 0)`;
		},
		destroy() {
			views.clear();
		}
	};
}