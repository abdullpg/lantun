// The line on a phone: a lock screen that receives it as notifications, a chat, a search field, one to
// a section of the song. Words arrive one at a time; whatever they push aside slides there.
import { Spring, screenOf, sectionsOf } from '../core.ts';
import { OUT, make, spring, step, type Room, type Scene } from './common.ts';

/** Words going into one element: a notification's text, a bubble, the search field. */
type Line = { el: HTMLElement; item: HTMLElement; said: number };

export function screens({ host, tl, calm, title }: Room): Scene {
	const world = host.appendChild(make('div', '', 'kx-screen'));
	const cam = { x: new Spring(0, 55, 12), y: new Spring(0, 55, 15), s: new Spring(1, 42, 10), r: new Spring(0, 40, 10) };
	let row = -1;
	/** Close on the line being written, or back far enough to see the phone. */
	let near = false;
	let since = 0;
	let kind = '';
	let list: HTMLElement | undefined;
	let line: Line | undefined;
	const text = (r: number) => tl.rows[r].map((w) => w.text).join(' ');
	/** The time on the phone is the time it is. */
	const now = () => new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });

	/** Do `change`, then let everything it moved in the list slide from where it was. */
	const glide = (change: () => void) => {
		const was = new Map([...(list?.children ?? [])].map((c) => [c as HTMLElement, (c as HTMLElement).offsetTop]));
		change();
		if (calm) return;
		for (const [c, top] of was) {
			const by = top - c.offsetTop;
			if (c.isConnected && by) c.animate([{ translate: `0 ${by}px` }, { translate: '0 0' }], { duration: 520, easing: spring() });
		}
	};

	/** A new item for line `r`, empty, where this kind of screen puts it. */
	const add = (r: number): Line => {
		if (kind === 'cari') {
			const find = list!;
			const bar = make('div', '', 'kx-bar');
			const field = make('div', '', 'kx-field');
			bar.append(make('i', '', 'kx-lens'), field);
			// The lines to come, offered as the next things to search for.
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
		// The newest on top, the way a phone stacks them.
		glide(() => {
			list!.prepend(item);
			while (list!.children.length > 4) list!.lastElementChild!.remove();
		});
		return { el: words, item, said: 0 };
	};

	/** The phone, or the bare search page, for the screen that line `r` falls on. */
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
		// What was already sung on this screen is there when it opens.
		if (kind !== 'cari') for (let k = Math.max(0, r - 2); k < r; k++) add(k).el.textContent = text(k);
		if (!calm) phone.animate([{ opacity: 0, translate: '0 14cqh', scale: 0.9, filter: 'blur(0.12em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 620, easing: spring() });
	};

	/** Where the camera looks: in on what is being written. */
	const look = (cut: boolean) => {
		if (!line) return;
		let [x, y] = [0, 0];
		for (let n: HTMLElement | null = line.item; n && n !== world; n = n.offsetParent as HTMLElement | null)
			[x, y] = [x + n.offsetLeft, y + n.offsetTop];
		const [W, H] = [host.clientWidth, host.clientHeight];
		const fx = W / 2 + (x + line.item.offsetWidth / 2 - W / 2) * (near ? 0.3 : 0.5);
		const fy = y + line.item.offsetHeight / 2;
		// Close: the phone's width takes most of the stage's, so the words are read from across a room.
		const phone = world.firstElementChild as HTMLElement;
		const s = near ? Math.max(1.15, Math.min(1.35, (W * 0.5) / phone.offsetWidth)) : kind === 'cari' ? 1.08 : 1.12;
		const tilt = kind === 'cari' ? 0 : row % 2 ? 1.6 : -1.6;
		const to = [W / 2 - fx * s, H * 0.5 - fy * s, s, tilt];
		// A phone that fits the stage stays whole on it: the camera slides no further than its edges,
		// with room left for the stage's own push and tilt.
		const [top, tall] = [phone.offsetTop * s, phone.offsetHeight * s];
		if (tall <= H * 0.89) to[1] = Math.max(H * 0.05 - top, Math.min(H * 0.94 - top - tall, to[1]));
		// Close up it runs off one end of the frame, never both: its top stays in sight for as long as
		// the line being written can still sit inside the picture.
		else to[1] = Math.min(Math.max(to[1], H * 0.04 - top), Math.max(to[1], H * 0.76 - fy * s));
		[cam.x, cam.y, cam.s, cam.r].forEach((c, n) => (cut ? c.set(to[n]) : c.aim(to[n])));
	};

	/** One more word at the end of the line, the item growing to take it. */
	const say = (word: string, wait: number) => {
		const l = line!;
		const span = make('span', word);
		const tall = l.item.offsetHeight;
		glide(() => {
			l.el.querySelector('.kx-caret')?.remove();
			l.el.append(span, ' ', make('i', '', 'kx-caret'));
		});
		l.said++;
		if (calm) return span;
		if (l.item.offsetHeight !== tall && tall)
			l.item.animate([{ height: `${tall}px` }, { height: `${l.item.offsetHeight}px` }], { duration: 300, easing: OUT });
		span.animate([{ opacity: 0, translate: '-0.45em 0', scale: 0.7, filter: 'blur(0.1em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 340, delay: wait, easing: spring(), fill: 'backwards' });
		return span;
	};

	let said: HTMLElement | undefined;
	// Words of an untimed line not typed yet. Each goes in when it is due: put in early and unseen,
	// it pushed the caret and the card ahead of the text.
	let due: { word: string; at: number }[] = [];
	let clock = 0;
	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			const fresh = w.row !== row;
			let built = false;
			if (fresh) {
				// Finish the line being left, then open a new one.
				if (line) {
					for (const x of tl.timed ? tl.rows[row].slice(line.said).map((w) => w.text) : due.map((d) => d.word)) say(x, 0);
				}
				due = [];
				line?.el.querySelector('.kx-caret')?.remove();
				built = !(w.row === row + 1 && screenOf(sectionsOf(tl)[w.row]) === kind);
				if (built) build(w.row);
				row = w.row;
				// A screen opens whole; then in on the lines, stepping back every third one.
				since = built ? 0 : since + 1;
				near = since % 3 !== 0;
				line = add(row);
				if (!calm && !built)
					line.item.animate(
						kind === 'kunci'
							? [{ opacity: 0, translate: '0 -130%', scale: 0.86 }, { opacity: 1 }]
							: [{ opacity: 0, translate: '0 2.4em', scale: 0.8 }, { opacity: 1 }],
						{ duration: 640, easing: spring() }
					);
				said = undefined;
			}
			const upto = i < 0 ? 0 : w.n + 1;
			// A line whose words are not timed is typed out word by word over most of the time it lasts.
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
		frame(dt) {
			clock += dt;
			while (due.length && due[0].at <= clock) said = say(due.shift()!.word, 0);
			if (line) look(false);
			const [x, y, s, r] = [cam.x, cam.y, cam.s, cam.r].map((c) => step(c, dt, calm));
			world.style.transform = `translate(${x}px,${y}px) scale(${s}) rotate(${r}deg)`;
		}
	};
}
