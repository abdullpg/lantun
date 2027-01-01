// Real things from an attic (CC0 photographs, `static/retro`), a new one each section, and the words
// put on each the way it takes words: typed on the sheet, written on the cassette's label or the
// record sleeve, lit on the tube.
import { sectionsOf, writing } from '../core.ts';
import { OUT, make, type Room, type Scene, arrive, leaveAside } from './common.ts';

const SETS = ['ketik', 'kaset', 'sampul', 'tv'] as const;
const PHOTO = { ketik: 'mesin-ketik', kaset: 'kaset', sampul: 'sampul', tv: 'televisi' };
// Every line frames the same thing anew and moves the lamp on it: [zoom, turn, lamp x, lamp y].
const SHOTS = [[1, 0, -22, -14], [1.14, 0, 10, -6], [1.06, 1.4, 24, 9], [1.1, -1.4, -10, 14]];

export function retro({ host, tl, calm }: Room): Scene {
	let set: (typeof SETS)[number] = 'ketik';
	let area: HTMLElement;
	let box: HTMLElement;
	let lamp: HTMLElement;
	let line: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	let part = -1;

	const build = () => {
		const old = box;
		set = SETS[part % SETS.length];
		box = make('div', '', `kx-set kx-set-${set}`);
		const img = box.appendChild(document.createElement('img'));
		img.alt = '';
		img.src = `/retro/${PHOTO[set]}.webp`;
		// The cassette's two hubs, cut from the same photograph, so that they can turn.
		if (set === 'kaset') box.append(make('i', '', 'kx-hub kx-hub-left'), make('i', '', 'kx-hub kx-hub-right'));
		area = box.appendChild(make('div', '', 'kx-area'));
		lamp = box.appendChild(make('i', '', 'kx-lamp'));
		// One thing is slid off the table as the next is slid on: never swapped on the spot.
		if (!old || calm) host.replaceChildren(box);
		else {
			host.append(box);
			const move = { duration: 560, easing: 'cubic-bezier(.65,0,.25,1)' };
			old.animate([{ translate: '0 0', filter: 'blur(0)' }, { translate: '-105cqw 0', filter: 'blur(0.12em)' }], { ...move, fill: 'forwards' }).finished.then(() => old.remove(), () => old.remove());
			box.animate([{ translate: '105cqw 0', filter: 'blur(0.12em)' }, { translate: '0 0', filter: 'blur(0)' }], move);
		}
		line = undefined;
	};

	/** Each word lands as this thing would put it there. */
	const land = (el: HTMLElement, k: number, ms: number) => {
		if (calm) return;
		const at = writing(spans.map((s) => s.textContent!), k, ms, tl.timed);
		if (set === 'ketik') {
			const keys = [...el.children] as HTMLElement[];
			keys.forEach((key, n) => {
				const delay = at.delay + (n * at.lasts) / keys.length;
				key.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 1, delay, fill: 'backwards' });
				// The type bar strikes: the whole sheet gives a little, every few letters.
				if (n % 3 === 0) area.animate([{ translate: '0.14cqw 0' }, { translate: '0 0' }], { duration: 110, delay, easing: OUT });
			});
		} else if (set === 'tv') {
			el.animate([{ opacity: 0, translate: '-0.3em 0', filter: 'blur(0.16em)' }, { opacity: 0.7, translate: '0.08em 0' }, { opacity: 1, translate: '0 0', filter: 'blur(0)' }], {
				duration: 240,
				easing: OUT
			});
		} else
			// A marker crossing the label, left to right: quick, or a half-drawn word reads as a cut one.
			el.animate([{ clipPath: 'inset(-20% 100% -20% -5%)' }, { clipPath: 'inset(-20% -5% -20% -5%)' }], { duration: Math.min(at.lasts, 220), delay: at.delay, fill: 'backwards', easing: 'linear' });
	};

	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				if (sectionsOf(tl)[row] !== part) {
					part = sectionsOf(tl)[row];
					build();
				}
				const [zoom, turn, lx, ly] = SHOTS[row % SHOTS.length];
				// The typewriter's sheet starts at the very top: pushed far in, its older lines are sliced off.
				box.style.transform = calm ? '' : `scale(${set === 'ketik' || set === 'kaset' ? Math.min(zoom, 1.06) : zoom}) rotate(${turn}deg)`;
				lamp.style.transform = `translate(${lx}%, ${ly}%)`;
				const texts = tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/);
				spans = texts.map((text) => {
					const span = make('span', set === 'ketik' ? '' : text);
					if (set === 'ketik') span.append(...[...text].map((c) => make('i', c)));
					return span;
				});
				// The sheet keeps what was typed before; the other things hold one line at a time.
				if (set === 'ketik') while (area.childElementCount > 2) area.firstElementChild!.remove();
				else {
					// Only as far as the label or the tube is wide: the words stay on their thing.
					if (line) leaveAside(line, calm, '10cqw');
					line?.remove();
				}
				line = area.appendChild(make('p', ''));
				if (set !== 'ketik') arrive(line, calm, '10cqw');
				line.append(...spans.flatMap((el) => [el, ' ']));
				area.style.fontSize = '';
				const over = line.offsetHeight / area.clientHeight;
				if (over > 1) area.style.fontSize = `${parseFloat(getComputedStyle(area).fontSize) / Math.sqrt(over * 1.15)}px`;
				// An older line that would be sliced by the top of the picture is let go.
				const roof = host.getBoundingClientRect().top;
				while (area.childElementCount > 1 && area.firstElementChild!.getBoundingClientRect().top < roof) area.firstElementChild!.remove();
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				land(el, k, w.end - w.start);
			});
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame() {}
	};
}
