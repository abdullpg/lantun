// What the kinetic styles share. Each builds its own nodes inside the host (styled by the file of
// the same name in `../css`), is told which word is being sung, and moves what it must on every
// frame. Only `transform`, `opacity` and the odd `filter` change per frame: nothing is laid out again.
import { Spring, drawOut, poseOf, springFor, type Timeline } from '../core.ts';

/** `show` answers with the word now being sung, where the style has one of its own to point at. */
export type Scene = { show(i: number): HTMLElement | void; frame(dt: number): void };
/** `title` is the song's, for the screens that name who is writing. */
export type Room = { host: HTMLElement; tl: Timeline; light: boolean; calm: boolean; title: string; artist: string; art?: string; lap?: number };

export const SPRING = 'linear(0, .36 12%, .73 23%, .94 34%, 1.012 46%, 1.016 58%, 1.004 72%, 1)';
export const OUT = 'cubic-bezier(.23,1,.32,1)';
export const spring = () => (CSS.supports('animation-timing-function', SPRING) ? SPRING : 'cubic-bezier(.34,1.4,.64,1)');

/** A browser breaks a word after its hyphens ("La-/da-/dee"): a word joiner holds it in one piece. */
export const tie = (text: string) => text.replace(/-(?=[^\s-])/g, '-\u2060');
export const make = (tag: string, text: string, cls = '') => {
	const el = document.createElement(tag);
	el.textContent = tie(text);
	el.className = cls;
	return el;
};
/** A word wider than its share of the stage is set smaller rather than cut at the edges. */
export const fit = (el: HTMLElement, host: HTMLElement, share: number) => {
	// A box of a set width hides a word that sticks out of it: its children count too.
	const wide = Math.max(el.offsetWidth, ...[...el.children].map((c) => (c as HTMLElement).offsetWidth || 0));
	const over = wide / (host.clientWidth * share);
	if (over > 1) el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) / over}px`;
};
/** Type need not sit level: each line takes its own slant, half the pose's so long ones still read. */
export const lean = (el: HTMLElement, row: number) => (el.style.rotate = `${poseOf(row)[0] * 0.5}deg`);
/** Under reduced motion a spring is where it is going at once. */
export const step = (s: Spring, dt: number, calm: boolean) => (calm ? (s.x = s.to) : s.step(dt));

/** A move timed to its word: a quick one snaps home, a normal one overshoots a touch, a long one
 *  swings in. */
export const feel = (ms: number) => {
	const { k, c } = springFor(ms);
	return { k: k * 1.8, c: c * 1.3 };
};

/** How many times a held vowel is repeated at most, one more for every fifth of a second held. */
export const DRAWN = 4;
export const hold = (el: HTMLElement, text: string, secs: number) => {
	const now = tie(drawOut(text, Math.max(0, Math.min(DRAWN, Math.floor((secs - 0.25) / 0.2)))));
	if (el.textContent !== now) el.textContent = now;
};

/** A pen's loop around a word, or two strokes under it, drawn after the word is written. */
export const stroke = (loop: boolean) => {
	const ns = 'http://www.w3.org/2000/svg';
	const svg = document.createElementNS(ns, 'svg');
	svg.setAttribute('viewBox', '0 0 100 40');
	svg.setAttribute('preserveAspectRatio', 'none');
	if (!loop) svg.setAttribute('class', 'kx-under');
	const path = svg.appendChild(document.createElementNS(ns, 'path'));
	path.setAttribute('d', loop
		? 'M58 3C24 0 3 9 3 21C4 33 34 40 63 38C89 36 99 28 97 18C95 8 74 1 38 5'
		: 'M2 35C30 31 66 33 98 30M12 39C40 36 62 38 86 36');
	path.setAttribute('vector-effect', 'non-scaling-stroke');
	return svg;
};

/** A line is carried off to the left as the next comes from the right: never swapped where it stands.
 *  The moves are added to whatever already places the element. */
const PASS: KeyframeAnimationOptions = { duration: 440, easing: 'cubic-bezier(.65,0,.25,1)', composite: 'add' };
const aside = (far: string) => ({ transform: `translateX(${far})` });
/** Motion blur: the smear peaks mid-move and resolves as the line lands, the way a shutter catches it. */
const SMEAR: Keyframe[] = [{ filter: 'blur(0)' }, { filter: 'blur(0.16em)', offset: 0.4 }, { filter: 'blur(0)' }];
const smear = (el: HTMLElement, ms = 440) => el.animate(SMEAR, { duration: ms, easing: 'cubic-bezier(.65,0,.25,1)' });
/** Leave a copy of `el` behind to slide away: call it before `el` is emptied or removed. */
export const leaveAside = (el: HTMLElement, calm: boolean, far = '70cqw') => {
	if (calm || !el.childElementCount) return;
	const ghost = el.cloneNode(true) as HTMLElement;
	ghost.querySelector('[data-singing]')?.removeAttribute('data-singing');
	Object.assign(ghost.style, { position: 'absolute', left: `${el.offsetLeft}px`, top: `${el.offsetTop}px`, width: `${el.offsetWidth}px`, margin: '0' });
	el.before(ghost);
	ghost.animate([aside('0px'), aside(`-${far}`)], { ...PASS, fill: 'forwards' });
	smear(ghost);
	// Gone before the next one is in: side by side mid-slide, two wide lines were read over each other.
	ghost.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 180, fill: 'forwards' }).finished.then(() => ghost.remove(), () => ghost.remove());
};
/** A line gives its place to the next where it stands, a copy going out of focus: for a line written
 *  on a thing or set beside a picture, which a slide would carry across it. Call it before `el` is
 *  emptied, then `focusIn` on the new line. */
export const fadeAway = (el: HTMLElement, calm: boolean) => {
	if (calm || !el.childElementCount) return;
	const ghost = el.cloneNode(true) as HTMLElement;
	ghost.querySelector('[data-singing]')?.removeAttribute('data-singing');
	Object.assign(ghost.style, { position: 'absolute', left: `${el.offsetLeft}px`, top: `${el.offsetTop}px`, width: `${el.offsetWidth}px`, margin: '0' });
	el.before(ghost);
	ghost.animate([{ opacity: 1, filter: 'blur(0)' }, { opacity: 0, filter: 'blur(0.16em)' }], { duration: 220, fill: 'forwards' }).finished.then(() => ghost.remove(), () => ghost.remove());
};
export const focusIn = (el: HTMLElement, calm: boolean) => {
	if (!calm) el.animate([{ opacity: 0, filter: 'blur(0.14em)' }, { opacity: 1, filter: 'blur(0)' }], { duration: 320, delay: 160, easing: OUT, fill: 'backwards' });
};
export const arrive = (el: HTMLElement, calm: boolean, far = '70cqw') => {
	if (calm) return;
	el.animate([aside(far), aside('0px')], PASS);
	smear(el);
	el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 240, delay: 120, fill: 'backwards' });
};
