// Turn / Rotor (level-up): 6 variasi tipografi editorial, pegas kamera cepat & responsif,
// transisi tajam tapi natural, dan sinkronisasi playback speed.
import { Spring } from '../core.ts';
import { OUT, spring, make, step, type Room, type Scene } from './common.ts';

const TONES = ['', ' kx-big', ' kx-second', ' kx-outline', ' kx-accent', ' kx-tag', ' kx-wide'] as const;

export function rotor({ host, tl, light, calm }: Room): Scene {
	type Item = { el: HTMLElement; x: number; y: number; turn: number; w: number; h: number };
	const KEPT = 7;
	const world = host.appendChild(make('div', '', 'kx-world'));
	// Pegas lebih responsif untuk transisi kata cepat.
	const cam = {
		x: new Spring(0, 290, 30),
		y: new Spring(0, 290, 30),
		a: new Spring(0, 210, 23),
		s: new Spring(1, 240, 26)
	};
	let items: Item[] = [];
	let shown = -2;

	const paceSpring = (ms: number) =>
		ms < 240 ? { k: 460, c: 40 } : ms > 750 ? { k: 180, c: 22 } : { k: 310, c: 31 };

	const place = (k: number) => {
		const w = tl.words[k];
		const tone = w.held ? ' kx-accent' : TONES[(k + w.row * 2) % TONES.length];
		const el = world.appendChild(make('span', '', `kx-turn${tone}`));
		el.appendChild(make('span', w.text, 'kx-face'));
		const [wide, high] = [el.offsetWidth, el.offsetHeight];
		const prev = items[items.length - 1];
		let [x, y, turn] = [0, 0, 0];
		if (prev) {
			const side = k % 5 === 0 ? -1 : k % 3 === 0 ? 1 : 0;
			turn = prev.turn + side * 90;
			const a = (prev.turn * Math.PI) / 180;
			const [cos, sin] = [Math.round(Math.cos(a)), Math.round(Math.sin(a))];
			const frame = (o: Item) => {
				const flat = (o.turn - prev.turn) % 180 === 0;
				return { u: o.x * cos + o.y * sin, v: o.y * cos - o.x * sin, w: flat ? o.w : o.h, h: flat ? o.h : o.w };
			};
			const laid = items.map(frame);
			const last = frame(prev);
			const [lw, lh] = side ? [high, wide] : [wide, high];
			const gap = high * 0.08;
			let u = last.u - last.w / 2 + lw / 2;
			let v = side > 0 ? last.v - last.h / 2 + lh / 2 : last.v + last.h / 2 - lh / 2;
			if (side) {
				const level = laid.filter((o) => Math.abs(o.v - v) < (o.h + lh) / 2);
				u =
					side > 0
						? Math.max(...level.map((o) => o.u + o.w / 2)) + lw / 2 + gap
						: Math.min(...level.map((o) => o.u - o.w / 2)) - lw / 2 - gap;
			} else {
				const above = laid.filter((o) => Math.abs(o.u - u) < (o.w + lw) / 2);
				v = Math.max(...above.map((o) => o.v + o.h / 2)) + lh / 2 + gap * 0.4;
			}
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
			items.forEach((o, n) => {
				const age = items.length - 1 - n;
				o.el.style.opacity = String(Math.max(0.14, 1 - age * 0.22));
				o.el.toggleAttribute('data-now', age === 0);
			});
			const dur = Math.max(120, tl.words[i].end - tl.words[i].start);
			const tune = paceSpring(dur);
			for (const c of [cam.x, cam.y, cam.a, cam.s]) Object.assign(c, tune);
			let zoom = Math.min(
				2.35,
				(host.clientWidth * 0.56) / Math.max(1, now.w),
				(host.clientHeight * 0.36) / Math.max(1, now.h),
				next ? cam.s.to * 1.75 : Infinity
			);
			const prev = items[items.length - 2];
			if (prev) {
				const a = (now.turn * Math.PI) / 180;
				const [cos, sin] = [Math.round(Math.cos(a)), Math.round(Math.sin(a))];
				const [dx, dy] = [prev.x - now.x, prev.y - now.y];
				const flat = (prev.turn - now.turn) % 180 === 0;
				const across = Math.abs(dx * cos + dy * sin) + (flat ? prev.w : prev.h) / 2;
				const down = Math.abs(dy * cos - dx * sin) + (flat ? prev.h : prev.w) / 2;
				zoom = Math.max(zoom * 0.56, Math.min(zoom, (host.clientWidth * 0.46) / Math.max(1, across), (host.clientHeight * 0.42) / Math.max(1, down)));
			}
			for (const [sp, to] of [
				[cam.x, now.x],
				[cam.y, now.y],
				[cam.a, now.turn],
				[cam.s, zoom]
			] as const)
				next ? sp.aim(to) : sp.set(to);

			if (next && !calm && !light) {
				now.el.firstElementChild!.animate(
					[
						{ opacity: 0, scale: 1.38, filter: 'blur(0.08em)' },
						{ opacity: 1, scale: 1, filter: 'blur(0)' }
					],
					{ duration: Math.max(100, Math.min(240, dur * 0.55)), easing: dur < 220 ? OUT : spring() }
				);
			}
			return now.el.firstElementChild as HTMLElement;
		},
		frame(dt, _bloom, speed = 1) {
			const sdt = dt * Math.max(0.7, Math.min(1.6, speed));
			const [x, y, a, s] = [cam.x, cam.y, cam.a, cam.s].map((c) => step(c, sdt, calm));
			world.style.transform = `scale(${s.toFixed(4)}) rotate(${(-a).toFixed(2)}deg) translate(${(-x).toFixed(1)}px,${(-y).toFixed(1)}px)`;
		},
		destroy() {
			items = [];
		}
	};
}