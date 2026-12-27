import { Spring, drawOut, stressed } from '../core.ts';
import { OUT, spring, make, fit, step, feel, DRAWN, hold, type Room, type Scene } from './common.ts';

/** A drum of words: the sung one fills the middle, the one just sung rolls up and away small, the
 *  one coming waits below. A turn smears, the way a fast move does on film. */
export function reel({ host, tl, light, calm }: Room): Scene {
	type Item = { el: HTMLElement; d: number; age: number; y: Spring; s: Spring; a: Spring; r: Spring };
	// Height as a share of the stage, scale, opacity and lean of the word d places from the sung one.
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
		// Sized for its longest form, so a drawn-out vowel never pushes it off the stage.
		if (w.held) el.textContent = drawOut(w.text, DRAWN);
		fit(el, host, 0.68);
		el.textContent = w.text;
		const [y, scale, , lean] = AT[d];
		const quick = (x: number) => new Spring(x, 380, 34);
		return { el, d, age: 0, y: quick(y * host.clientHeight), s: quick(scale), a: quick(0), r: quick(lean) };
	};
	// Copies trailing the word along its path: motion blur made of layers, which costs the compositor
	// next to nothing where a blur filter on type this size costs frames.
	const smear = (el: HTMLElement, from: number, to: number) => {
		for (let n = 1; n <= 3; n++) {
			const ghost = el.cloneNode(true) as HTMLElement;
			ghost.removeAttribute('data-singing');
			host.append(ghost);
			const at = (y: number, x: number, tall: number) => `translate(-50%,-50%) translateY(${y}px) scale(${x},${tall})`;
			ghost
				.animate(
					[
						{ opacity: 0.22 / n, transform: at(from, 1, 1) },
						{ opacity: 0, transform: at(to, 1 - 0.14 * n, 1.4 + 0.35 * n) }
					],
					{ duration: 180, delay: n * 14, easing: OUT, fill: 'both' }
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
			// Words faster than the trail would only pile copies on each other.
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
				for (const spring of [o.y, o.s, o.r]) Object.assign(spring, feel(lasts));
				for (const [spring, to] of [[o.y, y * host.clientHeight], [o.s, scale], [o.a, opacity], [o.r, lean]] as const) spring.aim(to);
				o.el.classList.toggle('kx-now', d === 0);
			}
			return live.get(i)?.el;
		},
		frame(dt) {
			for (const [k, o] of live) {
				const w = tl.words[k];
				// The sung word keeps coming closer for as long as it lasts: nothing on screen stands still.
				const near = o.d === 0 && !calm ? 1 + 0.12 * Math.min(1, ((o.age += dt) * 1000) / Math.max(200, w.end - w.start)) : 1;
				const scale = step(o.s, dt, calm) * near;
				o.el.style.transform = `translate(-50%,-50%) translateY(${step(o.y, dt, calm)}px) perspective(900px) rotateX(${step(o.r, dt, calm)}deg) scale(${scale})`;
				o.el.style.opacity = String(Math.max(0, Math.min(1, step(o.a, dt, calm))));
				if (w.held) hold(o.el, w.text, o.d === 0 && !calm ? o.age : 0);
			}
		}
	};
}
