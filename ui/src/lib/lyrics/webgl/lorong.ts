// Lorong (`lorong.css`): a gallery hung with the song's own cover (`hall.ts`), walked down one bay a
// line. Each line comes out of the depth and, once sung, goes on past the viewer.
import { peak } from '../kinetic/core.ts';
import { fadeAway, focusIn, make, spring, type Room, type Scene } from '../kinetic/styles/common.ts';
import { inside, lockup, sheet, sung } from '../kinetic/styles/posters.ts';
import { BAY, hall } from './hall.ts';

export function lorong(room: Room): Scene {
	const { calm, light } = room;
	const still = calm || light;
	const on = sheet(room, 'lorong');
	let world = light ? null : hall();
	on.ink('#e9edf6');
	let line: HTMLElement | undefined;
	let z = 0;
	let goal = 0;
	let turn = 0;
	let face = 0;
	let last = 1 / 60;
	let smoothBloom = 0;
	let open = false;
	let drawRaf = 0;
	const draw = () => {
		if (!open && on.field.isConnected && world?.canvas.parentElement === on.field) {
			world.draw(z, turn, last, smoothBloom);
		}
	};
	let back: HTMLElement | undefined;
	const fallback = () => {
		if (world) return;
		if (!back) {
			back = make('div', '', 'kx-lorong-back');
			if (room.art) {
				const hang = back.appendChild(make('div', '', 'kx-lorong-hang'));
				const img = hang.appendChild(document.createElement('img'));
				img.alt = '';
				img.onerror = () => hang.remove();
				img.src = room.art;
			}
			on.field.prepend(back);
			on.field.setAttribute('data-flat', '');
		}
	};

	let now: HTMLElement | undefined;
	const words = sung(room, {
		lit(el) {
			now = el;
		},
		build(texts, row) {
			const side = row % 2 ? -1 : 1;
			const v = row % 3;
			const old = line;
			if (old && calm) old.remove();
			else if (old) {
				const ov = Number(old.dataset.v);
				if (ov === 1) {
					fadeAway(old, calm);
					old.remove();
				} else {
					const gone = ov === 2
						? old.animate([{ transform: 'translateZ(0)', opacity: 1, filter: 'blur(0)' }, { transform: `translateZ(14cqmin) translateX(${-side * 26}cqw)`, opacity: 0, filter: 'blur(0.07em)' }], { duration: 460, easing: 'cubic-bezier(.55,0,.85,.4)', fill: 'forwards' })
						: old.animate([{ transform: 'translateZ(0)', opacity: 1, filter: 'blur(0)' }, { transform: 'translateZ(55cqmin)', opacity: 0, filter: 'blur(0.09em)' }], { duration: 420, easing: 'cubic-bezier(.55,0,1,.45)', fill: 'forwards' });
					gone.finished.then(() => old.remove(), () => old.remove());
				}
			}
			world = light ? null : hall();
			open = !!on.field.closest('.kx-stage')?.hasAttribute('data-glass');
			if (drawRaf) {
				cancelAnimationFrame(drawRaf);
				drawRaf = 0;
			}
			if (open) {
				world?.canvas.remove();
				back?.remove();
				back = undefined;
				on.field.removeAttribute('data-flat');
				on.field.setAttribute('data-open', '');
			} else if (world) {
				back?.remove();
				back = undefined;
				on.field.removeAttribute('data-flat');
				on.field.removeAttribute('data-open');
				if (world.canvas.parentElement !== on.field) {
					on.field.prepend(world.canvas);
					if (!calm) world.canvas.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 550, easing: 'ease-out' });
				}
				// Pastikan kanvas digambar ulang setelah layout stabil (penting saat buka ulang Theater / mode paused).
				drawRaf = requestAnimationFrame(() => {
					drawRaf = 0;
					draw();
				});
			} else {
				on.field.removeAttribute('data-open');
				fallback();
			}
			line = on.field.appendChild(make('div', '', 'kx-p-line'));
			line.dataset.side = side < 0 ? 'left' : 'right';
			line.dataset.v = String(v);
			if (room.tl.chorus.has(row)) line.dataset.ref = '';
			const set = line.appendChild(make('div', '', 'kx-lorong-set'));
			const spans = texts.map((t) => make('span', t));
			const k = peak(texts);
			if (spans[k]) spans[k].dataset.hero = '';
			const [rw, rh] = on.room();
			const portrait = rw < rh;
			const wide = rw * (portrait ? 0.92 : world && !open ? 0.5 : 0.62);
			if (row % 3 === 1) {
				const prose = set.appendChild(make('p', ''));
				prose.append(...spans.flatMap((el) => [el, ' ']));
				prose.style.fontSize = '100px';
				inside(prose, [wide, rh * 0.48]);
			} else lockup(set, spans, k, wide, rh * (row % 3 === 2 ? 0.66 : 0.78));
			set.style.transform = world && !open ? `rotateY(${-side * 6}deg)` : '';
			if (!calm) {
				if (v === 1) focusIn(set, calm);
				else if (v === 2)
					line.animate([{ transform: `translateX(${side * 22}cqw) translateZ(-24cqmin)`, opacity: 0 }, { transform: 'translateX(0) translateZ(-6cqmin)', opacity: 1 }], { duration: 620, easing: spring(), fill: 'forwards' });
				else
					line.animate([{ transform: `translateZ(-90cqmin) translateX(${side * 8}cqw)`, opacity: 0 }, { transform: 'translateZ(-8cqmin) translateX(0)', opacity: 1 }], { duration: 720, easing: spring(), fill: 'forwards' });
			}
			goal += BAY;
			face = side * 0.07;
			world?.hang(room.art ?? '', draw);
			if (still) {
				z = goal;
				turn = face;
			}
			draw();
			return spans;
		}
	});

	return {
		show(i) {
			words.show(i);
			return i < 0 ? undefined : now;
		},
		frame(dt, bloom = 0, speed = 1) {
			if (still) {
				if (!open) draw();
				return;
			}
			last = dt;
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			z += (goal - z) * Math.min(1, sdt * 3);
			goal += sdt * 0.28;
			turn += (face - turn) * Math.min(1, sdt * 1.5);
			smoothBloom += (bloom - smoothBloom) * Math.min(1, dt * 6);
			if (!open) draw();
		},
		destroy() {
			if (drawRaf) {
				cancelAnimationFrame(drawRaf);
				drawRaf = 0;
			}
			if (world && world.canvas.parentElement === on.field) world.canvas.remove();
		}
	};
}