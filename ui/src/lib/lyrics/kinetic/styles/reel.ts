import { Spring, drawOut, stressed } from '../core.ts';
import { OUT, make, fit, step, feel, DRAWN, hold, type Room, type Scene } from './common.ts';

export function reel({ host, tl, light, calm }: Room): Scene {
	type Item = { el: HTMLElement; d: number; age: number; y: Spring; s: Spring; a: Spring; r: Spring };
	const AT: Record<number, [number, number, number, number]> = {
		[-2]: [-0.5, 0.16, 0, 60],
		[-1]: [-0.34, 0.28, 0.92, 38],
		0: [0, 1, 1, 0],
		1: [0.34, 0.28, 0.75, -38],
		2: [0.5, 0.16, 0, -60]
	};
	const live = new Map<number, Item>();
	const marked = stressed(tl);
	let shown = -2;
	const born = (k: number, d: number): Item => {
		const w = tl.words[k];
		const boxed = marked.has(w) ? ' kx-boxed' : '';
		const el = make('div', w.text, `kx-word kx-reel kx-face-${Math.floor(w.row / 4) % 3}${boxed}`);
		host.append(el);
		if (w.held) el.textContent = drawOut(w.text, DRAWN);
		fit(el, host, 0.6);
		el.textContent = w.text;
		const [y, scale, , lean] = AT[d];
		const quick = (x: number) => new Spring(x, 380, 39);
		return { el, d, age: 0, y: quick(y * host.clientHeight), s: quick(scale), a: quick(0), r: quick(lean) };
	};
	const smear = (el: HTMLElement, from: number, to: number) => {
		for (let n = 1; n <= 3; n++) {
			const ghost = el.cloneNode(true) as HTMLElement;
			ghost.removeAttribute('data-singing');
			host.append(ghost);
			const at = (y: number, x: number, tall: number) => `translate(-50%,-50%) translateY(${y}px) scale(${x},${tall})`;
			ghost
				.animate(
					[
						{ opacity: 0.2 / n, transform: at(from, 1, 1) },
						{ opacity: 0, transform: at(to, 1 - 0.12 * n, 1.35 + 0.3 * n) }
					],
					{ duration: 170, delay: n * 14, easing: OUT, fill: 'both' }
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
			if (turned && !light && !calm && lasts > 260) {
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
				for (const sp of [o.y, o.s, o.r]) Object.assign(sp, feel(lasts));
				for (const [sp, to] of [
					[o.y, y * host.clientHeight],
					[o.s, scale],
					[o.a, opacity],
					[o.r, lean]
				] as const)
					sp.aim(to);
				o.el.classList.toggle('kx-now', d === 0);
			}
			return live.get(i)?.el;
		},
		frame(dt, _bloom, speed = 1) {
			const sdt = dt * Math.max(0.5, Math.min(2, speed));
			for (const [k, o] of live) {
				const w = tl.words[k];
				const near = o.d === 0 && !calm ? 1 + 0.12 * Math.min(1, ((o.age += sdt) * 1000) / Math.max(200, w.end - w.start)) : 1;
				const scale = step(o.s, dt, calm) * near;
				o.el.style.transform = `translate(-50%,-50%) translateY(${step(o.y, dt, calm)}px) perspective(900px) rotateX(${step(o.r, dt, calm)}deg) scale(${scale})`;
				o.el.style.opacity = String(Math.max(0, Math.min(1, step(o.a, dt, calm))));
				if (w.held) hold(o.el, w.text, o.d === 0 && !calm ? o.age : 0);
			}
		},
		destroy() {
			live.clear();
		}
	};
}