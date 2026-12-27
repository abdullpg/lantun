// After reference videos 21 and 22, frame by frame: one line typed rightward under a block cursor,
// a great gem growing in from the left edge, the word echoed in italic above and below where it
// lands, a double pen loop, dashes thrown off it, the named thing flying in, and the ground turning
// over halfway through a long line. Some lines ring the thing round the words instead, string the
// words across with it, or stack them beside it.
import { OUT, lean, make, spring, stroke, type Room, type Scene } from './common.ts';

/** Grounds in `../css/ketik.css`, every one turned from the cover's own hue. */
const GROUNDS = 4;
/** A thing a line can be about, and its picture (`static/emoji3d`, Fluent Emoji, MIT). */
const NAMED: [RegExp, string][] = [
	[/\b(phone|call(ed|ing)?|telepon|ponsel)\b/i, 'ponsel'],
	[/\b(heart|love[ds]?|cinta|hati|sayang)\b/i, 'hati'],
	[/\b(stars?|bintang)\b/i, 'bintang'],
	[/\b(flowers?|roses?|bunga|mawar)\b/i, 'tulip'],
	[/\b(rain|hujan)\b/i, 'hujan'],
	[/\b(moon|night|malam|bulan)\b/i, 'bulan'],
	[/\b(fire|burn(ing)?|api)\b/i, 'api'],
	[/\b(cry(ing)?|tears?|nangis)\b/i, 'tangis'],
	[/\b(think(ing)?|mind|pikir)\b/i, 'pikir'],
	[/\b(dream(ing|s)?|mimpi|sleep|tidur)\b/i, 'tidur'],
	[/\b(home|house|rumah|room|kamar)\b/i, 'rumah'],
	[/\b(car|drive|driving|mobil)\b/i, 'mobil']
];
const RING = 13;
const picture = (name: string, cls: string) => {
	const img = make('img', '', cls) as HTMLImageElement;
	img.alt = '';
	img.src = `/emoji3d/${name}.webp`;
	return img;
};

/** A short line that names a thing gets a show of its own; the rest are typed along the line. */
const layout = (row: number, words: number, thing: string | undefined) => {
	if (thing && words <= 4) return (['ring', 'spread'] as const)[row % 2];
	if (thing && row % 2) return 'column';
	return 'line';
};

export function ketik({ host, tl, calm }: Room): Scene {
	const page = host.appendChild(make('div', '', 'kx-ketik'));
	let sheet: HTMLElement | undefined;
	let line: HTMLElement;
	let spans: HTMLElement[] = [];
	let wear: ReturnType<typeof layout> = 'line';
	let thing: string | undefined;
	let gem: HTMLElement | undefined;
	let row = -1;
	let turned = false;

	const paint = (k: number) => (page.dataset.ground = String(k % GROUNDS));

	const set = (texts: string[]) => {
		paint(row);
		turned = false;
		thing = NAMED.find(([re]) => re.test(texts.join(' ')))?.[1];
		wear = layout(row, texts.length, thing);
		const old = sheet;
		if (old && !calm) {
			old.animate([{}, { opacity: 0, translate: '-14cqw 0', scale: '1.3 1', filter: 'blur(1.6cqh)' }], { duration: 200, easing: 'ease-in', fill: 'forwards' })
				.finished.then(() => old.remove(), () => {});
			// The picture tears into scan lines for a blink.
			const scan = page.appendChild(make('i', '', 'kx-scan'));
			scan.animate([{ opacity: 1, translate: '0 -3cqh' }, { opacity: 0, translate: '0 2cqh' }], { duration: 260, easing: 'steps(4)', fill: 'forwards' })
				.finished.then(() => scan.remove(), () => {});
		} else old?.remove();
		sheet = page.appendChild(make('div', '', `kx-leaf kx-lay-${wear}`));
		lean(sheet, row);
		gem = wear === 'line' || wear === 'column' ? sheet.appendChild(make('i', '', 'kx-gem')) : undefined;
		if (wear === 'column' && thing) sheet.appendChild(picture(thing, 'kx-prize'));
		if (wear === 'ring')
			for (let k = 0; k < RING; k++) {
				const token = sheet.appendChild(picture(thing!, 'kx-token'));
				token.style.animationDelay = `${-(k / RING) * 11}s`;
				if (!calm) token.animate([{ scale: 0 }, { scale: 1 }], { duration: 480, delay: k * 45, easing: spring(), fill: 'backwards' });
			}
		line = sheet.appendChild(make('p', ''));
		spans = texts.map((text) => {
			const span = make('span', '');
			span.append(...[...text].map((c) => make('i', c)));
			return span;
		});
		line.append(...spans.flatMap((el) => [el, ' ']));
		if (wear === 'spread') line.insertBefore(picture(thing!, 'kx-middle'), spans[Math.ceil(spans.length / 2)] ?? null);
		// A long line is set smaller before it is let run off the edge.
		if (wear === 'line') {
			const over = line.offsetWidth / (page.clientWidth * 0.86);
			// Typed all at once it cannot be followed by panning, so all of it must fit.
			if (over > 1) line.style.fontSize = `${parseFloat(getComputedStyle(line).fontSize) * Math.max(tl.timed ? 0.72 : 0.4, 1 / over)}px`;
		} else {
			// A column stands whole on the picture, and no word sticks out of its box.
			const widest = Math.max(...spans.map((el) => el.offsetWidth));
			const over = Math.max(line.offsetHeight / (page.clientHeight * 0.86), widest / line.clientWidth);
			if (over > 1) line.style.fontSize = `${parseFloat(getComputedStyle(line).fontSize) / (widest > line.clientWidth ? over : Math.sqrt(over))}px`;
		}
	};

	/** The word as it is typed, and everything that goes off around it. */
	const land = (el: HTMLElement, k: number, ms: number) => {
		const letters = [...el.children] as HTMLElement[];
		// A line timed as a whole is typed straight through, one pace for all of it.
		const each = tl.timed ? Math.max(36, Math.min(110, ms / letters.length)) : 40;
		// Words that arrive together are still typed one after the other.
		const from = tl.timed ? 0 : spans.slice(0, k).reduce((n, s) => n + s.childElementCount, 0) * each;
		letters.forEach((c, n) => {
			const delay = from + n * each;
			c.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 1, delay, fill: 'backwards' });
			// The block cursor stands right after the newest letter, and lingers on the last.
			c.animate([{ opacity: 1 }, { opacity: 1 }], { pseudoElement: '::after', duration: each, delay });
		});
		// The thin caret waits for the block to be done. Told to CSS: the caret does not exist yet.
		el.style.setProperty('--kx-typed', `${from + letters.length * each}ms`);
		// Such a line lands all at once: only its last word is made a fuss of.
		if (wear === 'ring' || wear === 'spread' || (!tl.timed && k < spans.length - 1)) return;
		if (thing && wear === 'line' && NAMED.some(([re, name]) => name === thing && re.test(el.textContent!))) {
			const prize = sheet!.appendChild(picture(thing, 'kx-flown'));
			prize.style.left = `${Math.min(84, (el.offsetLeft / page.clientWidth) * 100 + 7)}cqw`;
			prize.animate([{ opacity: 0, translate: '6cqw -18cqh', rotate: '50deg', filter: 'blur(1cqh)' }, { opacity: 1, translate: '0 0', rotate: '-8deg', filter: 'blur(0)' }], {
				duration: 520,
				easing: spring()
			});
		}
		// Every other short word is let be.
		if (el.textContent!.length < 4 && k % 2) return;
		const x = line.offsetLeft + el.offsetLeft + el.offsetWidth / 2 - (parseFloat(line.dataset.pan ?? '0') || 0);
		const y = line.offsetTop + el.offsetTop + el.offsetHeight / 2;
		if (wear === 'line')
			for (const [dy, cls] of [[-2.1, 'kx-over'], [1.15, 'kx-under-word']] as const) {
				const echo = sheet!.appendChild(make('b', el.textContent!, cls));
				echo.style.left = `${x}px`;
				echo.style.top = `${y + dy * el.offsetHeight}px`;
				echo.animate([{ opacity: 0, translate: `-50% ${dy * 0.3}em` }, { opacity: 0.85, translate: '-50% 0', offset: 0.3 }, { opacity: 0, translate: '-50% 0' }], {
					duration: 900,
					easing: OUT,
					fill: 'forwards'
				}).finished.then(() => echo.remove(), () => {});
			}
		for (let n = 0; n < 7; n++) {
			const tick = sheet!.appendChild(make('i', '', 'kx-tick'));
			tick.style.left = `${x}px`;
			tick.style.top = `${y}px`;
			const a = n * 51 + k * 23;
			const from = el.offsetWidth * 0.6;
			tick.animate(
				[
					{ transform: `rotate(${a}deg) translateX(${from}px) scaleX(1)`, opacity: 0.8 },
					{ transform: `rotate(${a}deg) translateX(${from + page.clientWidth * 0.13}px) scaleX(0.2)`, opacity: 0 }
				],
				{ duration: 620, easing: OUT, fill: 'forwards' }
			).finished.then(() => tick.remove(), () => {});
		}
		// One loop at a time, on the word that earns it.
		if (el.textContent!.length >= 5) {
			line.querySelectorAll('svg').forEach((s) => s.remove());
			for (const tilt of [-2.5, 2]) {
				const loop = el.appendChild(stroke(true));
				loop.style.rotate = `${tilt}deg`;
				loop.querySelector('path')!.animate([{ strokeDasharray: '700', strokeDashoffset: '700' }, { strokeDasharray: '700', strokeDashoffset: '0' }], {
					duration: 520,
					delay: tilt > 0 ? 130 : 0,
					easing: OUT,
					fill: 'backwards'
				});
			}
		}
	};

	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				row = w.row;
				set(tl.timed ? tl.rows[row].map((x) => x.text) : tl.rows[row][0].text.split(/\s+/));
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			// Halfway along a long line the ground turns over.
			if (!turned && wear === 'line' && spans.length >= 7 && upto > spans.length * 0.6) {
				turned = true;
				paint(row + 1);
			}
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				if (!calm) land(el, k, tl.timed ? w.end - w.start : 300);
			});
			const now = spans[Math.min(upto, spans.length) - 1];
			spans.forEach((el) => el.classList.toggle('kx-now', el === now));
			if (gem) gem.style.scale = String(0.45 + 0.75 * (upto / Math.max(1, spans.length)));
			// The line runs on past the edge: pan so the cursor stays in view.
			if (wear === 'line' && now) {
				const over = Math.max(0, line.offsetLeft + now.offsetLeft + now.offsetWidth - page.clientWidth * 0.9);
				line.dataset.pan = String(over);
				line.style.translate = `${-over}px 0`;
			}
			return now;
		},
		frame() {}
	};
}
