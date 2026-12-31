// Pop: transisi fade & gerak halus tanpa glow neon generik, dilengkapi scrim proteksi kontras
// agar tipografi selalu terbaca jelas di atas thumbnail lagu apa pun + sinkronisasi playback speed.
import { drawOut } from '../core.ts';
import { OUT, spring, make, fit, DRAWN, hold, type Room, type Scene } from './common.ts';

export function pop({ host, tl, light, calm }: Room): Scene {
	// Scrim lembut di belakang teks agar warna tidak kalah oleh sampul terang/ramai.
	host.appendChild(make('i', '', 'kx-pop-scrim'));
	let box: HTMLElement | undefined;
	let row = -1;
	let pile: HTMLElement[] = [];
	let shown = -1;
	let said: HTMLElement | undefined;
	let drawn: { el: HTMLElement; text: string; secs: number } | undefined;

	const enter = (el: Element, from: Keyframe, delay: number, lasts: number) =>
		el.animate(
			calm
				? [{ opacity: 0 }, { opacity: 1 }]
				: [
						{ ...from, filter: light ? 'none' : 'blur(0.08em)' },
						{ opacity: 1, transform: 'none', filter: 'blur(0)' }
					],
			{
				duration: Math.max(220, Math.min(580, lasts * 1.1)),
				delay,
				easing: calm || lasts < 260 ? OUT : spring(),
				fill: 'both'
			}
		);

	const leave = (el: Element, to: Keyframe) =>
		el
			.animate(
				[
					{ opacity: 1, filter: 'blur(0)' },
					calm ? { opacity: 0 } : { ...to, filter: light ? 'none' : 'blur(0.08em)' }
				],
				{ duration: 240, easing: OUT, fill: 'forwards' }
			)
			.finished.then(() => el.remove(), () => el.remove());

	return {
		show(i) {
			if (i < 0) return;
			if (i === shown) return said;
			shown = i;
			const w = tl.words[i];
			const kind = (['pile', 'letters', 'solid', 'slide', 'strip'] as const)[w.row % 5];
			const stacked = kind === 'pile' || kind === 'strip';
			if (w.row !== row) {
				row = w.row;
				if (box) leave(box, { opacity: 0, transform: 'translateX(-28cqw) scale(0.95)' });
				box = make('div', '', stacked ? (kind === 'strip' ? 'kx-pile kx-strips' : 'kx-pile') : `kx-mid kx-${kind}`);
				host.append(box);
				pile = [];
				if (stacked) {
					let phrase: HTMLElement | undefined;
					let length = 0;
					const room = Math.max(8, Math.ceil(tl.rows[row].reduce((n, x) => n + x.text.length + 1, 0) / 5));
					for (const x of tl.rows[row]) {
						if (!phrase || length + x.text.length > room) {
							phrase = box.appendChild(make('div', '', 'kx-phrase'));
							length = 0;
						}
						length += x.text.length + 1;
						pile.push(make('span', x.text));
						phrase.append(pile[pile.length - 1], ' ');
					}
					box.style.setProperty('--rows', String(box.children.length));
					for (const line of box.children) fit(line as HTMLElement, host, 0.66);
				}
			}
			const n = i - tl.rows[row][0].n - tl.words.findIndex((x) => x.row === row);
			if (stacked) {
				pile.forEach((el, k) => (el.style.opacity = k < n ? '1' : ''));
				for (const line of box!.children) line.classList.remove('kx-on');
				for (const el of pile.slice(0, n + 1)) el.parentElement!.classList.add('kx-on');
				const el = (said = pile[n]);
				if (!el) return;
				const a = el.getBoundingClientRect();
				const c = host.getBoundingClientRect();
				const dx = c.left + c.width / 2 - (a.left + a.width / 2);
				enter(
					el,
					{ opacity: 0, transform: light ? 'translateX(.35em)' : `translate(${(dx * 0.45).toFixed(1)}px, 0) scale(1.45)` },
					n ? 25 : 0,
					w.end - w.start
				);
				if (light || calm || kind === 'strip') return el;
				for (const other of pile.slice(0, n)) {
					const ox = other.offsetLeft + other.offsetWidth / 2 - (el.offsetLeft + el.offsetWidth / 2);
					const push = 0.12 * Math.max(0, 1 - Math.hypot(ox, other.offsetTop - el.offsetTop) / Math.max(1, el.offsetHeight * 4));
					if (push)
						other.animate(
							[{ translate: '0 0' }, { translate: `${Math.sign(ox) * push}em 0`, offset: 0.35 }, { translate: '0 0' }],
							{ duration: 440, delay: 140, easing: OUT }
						);
				}
				return el;
			}
			for (const old of [...box!.children])
				leave(
					old,
					kind === 'letters'
						? { opacity: 0, transform: 'translateX(-22cqw) scale(0.94)' }
						: kind === 'solid'
							? { opacity: 0, transform: 'scale(1.18)' }
							: { opacity: 0, transform: 'translateX(24cqw) skewX(8deg)' }
				);
			const el = (said = make('span', ''));
			if (kind === 'letters') {
				const text = w.held ? drawOut(w.text, DRAWN) : w.text;
				const chars = [...text].map((c) => el.appendChild(make('span', c, 'kx-ch')));
				chars[(w.n * 3 + 1) % chars.length].classList.add('kx-odd');
				box!.append(el);
				fit(el, host, 0.64);
				const stepMs = Math.min(48, ((w.end - w.start) * 0.48) / Math.max(1, chars.length));
				chars.forEach((c, k) => {
					const u = chars.length > 1 ? k / (chars.length - 1) - 0.5 : 0;
					c.style.translate = `0 ${u * u * 0.5}em`;
					c.style.rotate = `${u * 12}deg`;
					enter(c, { opacity: 0, transform: `translate(${u * -1.1}em, 0.25em) rotate(${u * -45}deg) scale(1.35)` }, k * stepMs, w.end - w.start);
				});
				drawn = undefined;
				return el;
			}
			const tall = el.appendChild(make('span', w.held ? drawOut(w.text, DRAWN) : w.text, 'kx-tall'));
			box!.append(el);
			fit(el, host, 0.64);
			if (kind === 'solid')
				tall.style.transform = `scaleY(${Math.max(1, Math.min(1.72, (host.clientHeight * 0.58) / Math.max(1, el.offsetHeight)))})`;
			tall.textContent = w.text;
			drawn = w.held && !calm ? { el: tall, text: w.text, secs: 0 } : undefined;
			enter(
				el,
				kind === 'solid'
					? { opacity: 0, transform: `translateX(${w.n % 2 ? 14 : -14}cqw) scale(.76) rotate(${w.n % 2 ? 4 : -4}deg)` }
					: { opacity: 0, transform: 'translateX(-24cqw) skewX(-12deg)' },
				50,
				w.end - w.start
			);
			return el;
		},
		frame(dt, _bloom, speed = 1) {
			if (drawn) hold(drawn.el, drawn.text, (drawn.secs += dt * Math.max(0.5, Math.min(2, speed))));
		},
		destroy() {
			drawn = undefined;
			pile = [];
		}
	};
}