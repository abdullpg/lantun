// What every look gets on top of its own moves: the letters of the word being sung arrive one by one
// and keep swaying, the things in the picture jump to it, and the camera is hit by it. Everything is
// added to whatever already places an element, and nothing bobs up and down.

/** Looks that are read like a page or a screen: their letters stay put. */
const PAGES = new Set(['halaman', 'paragraf', 'editorial', 'tulisan', 'brat', 'stiker', 'layar', 'ketik']);
/** Looks whose words sit on an object: moving the object would leave them behind. */
const FIXED = new Set(['retro', 'cd', 'layar']);
const PROPS = 'img, .kx-p-round, .kx-p-frame, .kx-p-print, .kx-p-art';

const at = (transform: string, more: Keyframe = {}): Keyframe => ({ transform, ...more });
/** Ways a letter is struck as its word is sung, one to a line. `s` is -1 or 1 by the letter. None
 *  starts from nothing: a word already on screen must not blink out to come in again. */
const IN: ((s: number) => Keyframe[])[] = [
	(s) => [at('none'), at(`translate(0, -0.34em) rotate(${s * 24}deg)`, { offset: 0.35 }), at('translate(0, 0.08em)', { offset: 0.75 }), at('none')],
	() => [at('none'), at('scale(1.9)', { offset: 0.3 }), at('scale(0.88)', { offset: 0.7 }), at('none')],
	() => [at('none'), at('perspective(6em) rotateY(68deg)', { offset: 0.35 }), at('perspective(6em) rotateY(-20deg)', { offset: 0.75 }), at('none')],
	(s) => [at('none'), at(`translate(${s * 0.34}em, 0) skewX(${-s * 26}deg)`, { offset: 0.35 }), at(`translate(${-s * 0.08}em, 0)`, { offset: 0.75 }), at('none')],
	(s) => [at('none'), at(`rotate(${s * 40}deg) scale(0.66)`, { offset: 0.3 }), at(`rotate(${-s * 10}deg) scale(1.3)`, { offset: 0.7 }), at('none')],
	() => [at('none'), at('scale(1.5, 0.56)', { offset: 0.3 }), at('scale(0.76, 1.4)', { offset: 0.6 }), at('scale(1.08, 0.94)', { offset: 0.82 }), at('none')]
];

/** A word's letters as elements of their own, or none where it cannot be taken apart. */
function letters(word: HTMLElement): HTMLElement[] {
	const kids = [...word.children] as HTMLElement[];
	if (kids.length) return kids.every((c) => c.tagName === 'B') ? kids : [];
	const text = word.textContent ?? '';
	if (!text.trim() || /\s\S/.test(text) || text.length > 18 || !(word instanceof HTMLElement)) return [];
	word.style.whiteSpace = 'nowrap';
	word.replaceChildren(
		...[...text].map((c) => {
			const b = document.createElement('b');
			b.textContent = c;
			b.style.cssText = 'display:inline-block;font:inherit;white-space:pre';
			return b;
		})
	);
	return [...word.children] as HTMLElement[];
}

export function mover() {
	let line = -1;
	let beat = 0;
	const hit = (el: Element, frames: Keyframe[], duration: number, delay = 0) =>
		el.animate(frames, { duration, delay, easing: 'cubic-bezier(.2,.8,.3,1)', composite: 'add', fill: 'backwards' });
	return (host: HTMLElement, look: string, word: HTMLElement | undefined, row: number, held: boolean, chorus: boolean, lap = 0) => {
		const fresh = [...host.querySelectorAll<HTMLElement>('.kx-hit:not([data-moved])')];
		if (word && !word.dataset.moved && !fresh.includes(word)) fresh.push(word);
		const turned = row !== line;
		if (!turned && !fresh.length) return;
		line = row;
		beat++;
		// A seek lights a whole page at once: only the last few move.
		for (const [n, el] of fresh.slice(-10).entries()) {
			el.dataset.moved = '1';
			const parts = PAGES.has(look) ? [] : letters(el);
			parts.forEach((b, j) => {
				const s = j % 2 ? 1 : -1;
				b.animate(IN[held ? 1 : (row + lap * 2) % IN.length](s), { duration: 480, delay: n * 60 + j * 38, easing: 'cubic-bezier(.2,.8,.3,1)' });
				b.animate([{ rotate: `${-s * 3}deg`, scale: '1' }, { rotate: `${s * 3}deg`, scale: '1.04' }], {
					duration: 640 + (j % 3) * 150,
					delay: 460 + j * 60,
					direction: 'alternate',
					iterations: Infinity,
					easing: 'ease-in-out'
				});
			});
		}
		const side = (row + lap) % 2 ? 1 : -1;
		if (turned) hit(host, [at(`translateX(${side * 3}cqw) rotate(${side * 3.5}deg) scale(1.13)`), at('none')], 620);
		if (held || (turned && chorus))
			hit(host, ['0, 0deg', '-1.6cqw, -1.4deg', '1.3cqw, 1.1deg', '-0.8cqw, -0.6deg', '0.4cqw, 0.3deg', '0, 0deg'].map((k) => {
				const [x, r] = k.split(', ');
				return at(`translateX(${x}) rotate(${r})`);
			}), 480);
		else if (!turned) hit(host, [at(`scale(1.045) rotate(${(beat % 2 ? 1 : -1) * 0.5}deg)`), at('none')], 260);
		if (FIXED.has(look)) return;
		const things = [...host.querySelectorAll<HTMLElement>(PROPS)];
		const fresher = things.filter((el) => !el.dataset.moved);
		fresher.forEach((el, k) => {
			el.dataset.moved = '1';
			hit(el, [at(`translateX(${(k % 2 ? 1 : -1) * 45}%) rotate(${(k % 2 ? 1 : -1) * 70}deg) scale(0.4)`), at('rotate(0deg) scale(1.12)', { offset: 0.7 }), at('none')], 700, k * 70);
		});
		if (!fresher.length && things.length) {
			hit(things[beat % things.length], [at('none'), at(`rotate(${(beat % 2 ? 1 : -1) * 18}deg) scale(1.22)`, { offset: 0.35 }), at('none')], 460);
			if (held) things.forEach((el, k) => hit(el, [at('none'), at('scale(1.2)', { offset: 0.4 }), at('none')], 500, k * 50));
		}
	};
}
