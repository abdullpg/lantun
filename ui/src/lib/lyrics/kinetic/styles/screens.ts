// The line on a phone: menghilangkan forced synchronous layout 60fps (look() hanya dipanggil saat
// baris atau kata berubah, bukan di setiap frame) + sinkronisasi playback speed.
import { Spring, screenOf, sectionsOf } from '../core.ts';
import { OUT, make, spring, step, type Room, type Scene } from './common.ts';

type Line = { el: HTMLElement; item: HTMLElement; said: number };

export function screens({ host, tl, calm, title }: Room): Scene {
	const world = host.appendChild(make('div', '', 'kx-screen'));
	const cam = { x: new Spring(0, 55, 12), y: new Spring(0, 55, 15), s: new Spring(1, 42, 10), r: new Spring(0, 40, 10) };
	let row = -1;
	let near = false;
	let since = 0;
	let kind = '';
	let list: HTMLElement | undefined;
	let line: Line | undefined;
	const text = (r: number) => tl.rows[r].map((w) => w.text).join(' ');
	const now = () => new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });

	const glide = (change: () => void) => {
		const was = new Map([...(list?.children ?? [])].map((c) => [c as HTMLElement, (c as HTMLElement).offsetTop]));
		change();
		if (calm) return;
		for (const [c, top] of was) {
			const by = top - c.offsetTop;
			if (c.isConnected && by) c.animate([{ translate: `0 ${by}px` }, { translate: '0 0' }], { duration: 500, easing: spring() });
		}
	};

	const add = (r: number): Line => {
		if (kind === 'cari') {
			const find = list!;
			const bar = make('div', '', 'kx-bar');
			const field = make('div', '', 'kx-field');
			bar.append(make('i', '', 'kx-lens'), field);
			const next = make('div', '', 'kx-suggest');
			for (let k = r + 1; k < Math.min(tl.rows.length, r + 4); k++) next.appendChild(make('p', text(k))).prepend(make('i', '', 'kx-lens'));
			find.replaceChildren(make('p', 'Lantun', 'kx-brand'), bar, next);
			return { el: field, item: bar, said: 0 };
		}
		if (kind === 'obrolan') {
			const mine = Math.floor(r / 2) % 2 === 0;
			const item = make('div', '', mine ? 'kx-msg kx-mine' : 'kx-msg');
			const bubble = item.appendChild(make('div', '', 'kx-bubble'));
			item.append(make('small', now()));
			glide(() => {
				list!.append(item);
				while (list!.children.length > 7) list!.firstElementChild!.remove();
			});
			return { el: bubble, item, said: 0 };
		}
		const item = make('div', '', 'kx-card');
		const body = make('div', '', 'kx-body');
		const head = body.appendChild(make('div', '', 'kx-head'));
		head.append(make('b', title), make('small', now()));
		const words = body.appendChild(make('p', ''));
		item.append(make('i', '', 'kx-art'), body);
		glide(() => {
			list!.prepend(item);
			while (list!.children.length > 4) list!.lastElementChild!.remove();
		});
		return { el: words, item, said: 0 };
	};

	const build = (r: number) => {
		kind = screenOf(sectionsOf(tl)[r]);
		host.dataset.screen = kind;
		const phone = make('div', '', 'kx-phone');
		const status = make('div', '', 'kx-status');
		status.append(make('span', now()), make('i', '', 'kx-signal'), make('i', '', 'kx-battery'));
		phone.append(status, make('i', '', 'kx-notch'));
		if (kind === 'kunci') {
			const day = new Date().toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' });
			phone.append(make('p', day, 'kx-date'), make('p', now(), 'kx-clock'));
		}
		if (kind === 'obrolan') {
			const top = make('div', '', 'kx-contact');
			top.append(make('i', '', 'kx-art'), make('b', title));
			phone.append(top);
		}
		list = phone.appendChild(make('div', '', kind === 'cari' ? 'kx-find' : kind === 'obrolan' ? 'kx-talk' : 'kx-lock'));
		if (kind === 'obrolan') phone.append(make('div', '', 'kx-input'));
		world.replaceChildren(phone);
		if (kind !== 'cari') for (let k = Math.max(0, r - 2); k < r; k++) add(k).el.textContent = text(k);
		if (!calm)
			phone.animate(
				[
					{ opacity: 0, translate: '0 14cqh', scale: 0.9, filter: 'blur(0.1em)' },
					{ opacity: 1, filter: 'blur(0)' }
				],
				{ duration: 600, easing: spring() }
			);
	};

	const look = (cut: boolean) => {
		if (!line) return;
		let [x, y] = [0, 0];
		for (let n: HTMLElement | null = line.item; n && n !== world; n = n.offsetParent as HTMLElement | null)
			[x, y] = [x + n.offsetLeft, y + n.offsetTop];
		const [W, H] = [host.clientWidth, host.clientHeight];
		const fx = W / 2 + (x + line.item.offsetWidth / 2 - W / 2) * (near ? 0.3 : 0.5);
		const fy = y + line.item.offsetHeight / 2;
		const phone = world.firstElementChild as HTMLElement;
		if (!phone) return;
		const s = near ? Math.max(1.15, Math.min(1.35, (W * 0.5) / Math.max(1, phone.offsetWidth))) : kind === 'cari' ? 1.08 : 1.12;
		const tilt = kind === 'cari' ? 0 : row % 2 ? 1.6 : -1.6;
		const to = [W / 2 - fx * s, H * 0.5 - fy * s, s, tilt];
		const [top, tall] = [phone.offsetTop * s, phone.offsetHeight * s];
		if (tall <= H * 0.89) to[1] = Math.max(H * 0.05 - top, Math.min(H * 0.94 - top - tall, to[1]));
		else to[1] = Math.min(Math.max(to[1], H * 0.04 - top), Math.max(to[1], H * 0.76 - fy * s));
		[cam.x, cam.y, cam.s, cam.r].forEach((c, n) => (cut ? c.set(to[n]) : c.aim(to[n])));
	};

	const say = (word: string, wait: number) => {
		const l = line!;
		const span = make('span', word);
		const tall = l.item.offsetHeight;
		glide(() => {
			l.el.querySelector('.kx-caret')?.remove();
			l.el.append(span, ' ', make('i', '', 'kx-caret'));
		});
		l.said++;
		if (!calm) {
			if (l.item.offsetHeight !== tall && tall)
				l.item.animate([{ height: `${tall}px` }, { height: `${l.item.offsetHeight}px` }], { duration: 280, easing: OUT });
			span.animate(
				[
					{ opacity: 0, translate: '-0.4em 0', scale: 0.75, filter: 'blur(0.08em)' },
					{ opacity: 1, filter: 'blur(0)' }
				],
				{ duration: 320, delay: wait, easing: spring(), fill: 'backwards' }
			);
		}
		look(false);
		return span;
	};

	let said: HTMLElement | undefined;
	let due: { word: string; at: number }[] = [];
	let clock = 0;

	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			const fresh = w.row !== row;
			let built = false;
			if (fresh) {
				if (line) {
					for (const x of tl.timed ? tl.rows[row].slice(line.said).map((w) => w.text) : due.map((d) => d.word)) say(x, 0);
				}
				due = [];
				line?.el.querySelector('.kx-caret')?.remove();
				built = !(w.row === row + 1 && screenOf(sectionsOf(tl)[w.row]) === kind);
				if (built) build(w.row);
				row = w.row;
				since = built ? 0 : since + 1;
				near = since % 3 !== 0;
				line = add(row);
				if (!calm && !built)
					line.item.animate(
						kind === 'kunci'
							? [{ opacity: 0, translate: '0 -130%', scale: 0.86 }, { opacity: 1 }]
							: [{ opacity: 0, translate: '0 2.4em', scale: 0.8 }, { opacity: 1 }],
						{ duration: 600, easing: spring() }
					);
				said = undefined;
			}
			const upto = i < 0 ? 0 : w.n + 1;
			const words = tl.timed || i < 0 ? tl.rows[row].slice(line!.said, upto).map((x) => x.text) : line!.said ? [] : tl.rows[row][0].text.split(/\s+/);
			const whole = tl.rows[row][0];
			const pace = tl.timed ? 30 : Math.max(120, Math.min(420, ((whole.end - whole.start) * 0.7) / Math.max(1, words.length)));
			if (tl.timed || calm) words.forEach((word, k) => (said = say(word, k * pace)));
			else if (words.length) {
				said = say(words[0], 0);
				due = words.slice(1).map((word, k) => ({ word, at: clock + ((k + 1) * pace) / 1000 }));
			}
			look(built);
			return said;
		},
		frame(dt, _bloom, speed = 1) {
			clock += dt * Math.max(0.5, Math.min(2, speed));
			while (due.length && due[0].at <= clock) said = say(due.shift()!.word, 0);
			const [x, y, s, r] = [cam.x, cam.y, cam.s, cam.r].map((c) => step(c, dt, calm));
			world.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0) scale(${s.toFixed(4)}) rotate(${r.toFixed(2)}deg)`;
		},
		destroy() {
			due = [];
		}
	};
}