import { Spring } from '../core.ts';
import { spring, make, step, feel, type Room, type Scene } from './common.ts';

/** Words joined end to end, every third turned a quarter, and the camera turning with them so the
 *  newest always reads upright and large. */
export function rotor({ host, tl, light, calm }: Room): Scene {
	type Item = { el: HTMLElement; x: number; y: number; turn: number; w: number; h: number };
	/** How many words stay on the table behind the newest. */
	const KEPT = 6;
	const world = host.appendChild(make('div', '', 'kx-world'));
	const cam = { x: new Spring(0, 190, 25), y: new Spring(0, 190, 28), a: new Spring(0, 120, 16), s: new Spring(1, 160, 21) };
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
			let u = last.u - last.w / 2 + lw / 2;
			let v = side > 0 ? last.v - last.h / 2 + lh / 2 : last.v + last.h / 2 - lh / 2;
			// Only the words level with the new one can be in its way. Measured against the whole table
			// it landed far off, and the word it follows was left outside the screen.
			if (side) {
				const level = laid.filter((o) => Math.abs(o.v - v) < (o.h + lh) / 2);
				u = side > 0
					? Math.max(...level.map((o) => o.u + o.w / 2)) + lw / 2 + gap
					: Math.min(...level.map((o) => o.u - o.w / 2)) - lw / 2 - gap;
			} else {
				const above = laid.filter((o) => Math.abs(o.u - u) < (o.w + lw) / 2);
				v = Math.max(...above.map((o) => o.v + o.h / 2)) + lh / 2;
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
			items.forEach((o, n) => (o.el.style.opacity = String(Math.max(0.2, 1 - (items.length - 1 - n) * 0.2))));
			for (const c of [cam.x, cam.y, cam.a, cam.s]) Object.assign(c, feel(tl.words[i].end - tl.words[i].start));
			let zoom = Math.min(2.2, (host.clientWidth * 0.52) / now.w, (host.clientHeight * 0.34) / now.h, next ? cam.s.to * 1.7 : Infinity);
			const prev = items[items.length - 2];
			if (prev) {
				// The word before stays whole too, as far as the newest can still be read large: half a
				// word past the edge looked like a fault.
				const a = (now.turn * Math.PI) / 180;
				const [cos, sin] = [Math.round(Math.cos(a)), Math.round(Math.sin(a))];
				const [dx, dy] = [prev.x - now.x, prev.y - now.y];
				const flat = (prev.turn - now.turn) % 180 === 0;
				const across = Math.abs(dx * cos + dy * sin) + (flat ? prev.w : prev.h) / 2;
				const down = Math.abs(dy * cos - dx * sin) + (flat ? prev.h : prev.w) / 2;
				zoom = Math.max(zoom * 0.55, Math.min(zoom, (host.clientWidth * 0.45) / across, (host.clientHeight * 0.4) / down));
			}
			for (const [spring, to] of [[cam.x, now.x], [cam.y, now.y], [cam.a, now.turn], [cam.s, zoom]] as const)
				next ? spring.aim(to) : spring.set(to);
			if (next && !calm && !light)
				now.el.firstElementChild!.animate([{ opacity: 0, scale: 1.6, filter: 'blur(0.12em)' }, { opacity: 1, scale: 1, filter: 'blur(0)' }], {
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
