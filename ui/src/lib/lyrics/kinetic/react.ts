/** Now and then a picture and a few words answer what is being sung. What sets one off, and what it
 *  says and does, is all in `reactions.json`. */
import data from './reactions.json' with { type: 'json' };

export type Reaction = { emoji: string; move: string; say: string };
type Rule = { words?: string; emoji: string; move: string; id: string[]; en: string[] };

// A word, with the endings Indonesian and English hang on it.
const RULES = (data.rules as Rule[]).map((r) => ({ r, re: new RegExp(`^(?:${r.words})(?:ku|mu|nya|lah|s)?$`) }));
const bare = (word: string) => word.toLowerCase().replace(/[^\p{L}-]/gu, '');

/** Seldom: at least this long between two, and this long with nothing before a passing one. */
export const GAP = 7000;
export const IDLE = 24000;

export function reactor(lang: 'id' | 'en') {
	let last = -Infinity;
	let prev = '';
	let n = 0;
	const out = (r: Rule, ms: number): Reaction => {
		last = ms;
		prev = r.emoji;
		const said = r[lang];
		return { emoji: r.emoji, move: r.move, say: said[n++ % said.length] };
	};
	/** The reaction to `word` sung at `ms`, if it is time for one. `ends` marks a line's last word. */
	return (word: string, ms: number, ends: boolean): Reaction | undefined => {
		// A jump back in the song starts the counting over.
		if (ms < last) last = -Infinity;
		if (ms - last < GAP) return;
		const rule = RULES.find((x) => x.r.emoji !== prev && x.re.test(bare(word)))?.r;
		if (rule) return out(rule, ms);
		if (ends && ms - Math.max(0, last) >= IDLE) return out((data.idle as Rule[])[n % data.idle.length], ms);
	};
}

/** How each picture arrives (`in`) and what it then does while it stays (`live`). */
const MOVES: Record<string, { in: Keyframe[]; live: Keyframe[]; ms: number }> = {
	pop: { in: [{ scale: 0, rotate: '-25deg' }, { scale: 1, rotate: '0deg' }], live: [{ scale: 1 }, { scale: 1.08 }], ms: 900 },
	drop: { in: [{ translate: '0 -60vh', rotate: '-20deg' }, { translate: '0 0', rotate: '0deg' }], live: [{ translate: '0 0' }, { translate: '0 0.8vh' }], ms: 700 },
	beat: { in: [{ scale: 0 }, { scale: 1.25, offset: 0.7 }, { scale: 1 }], live: [{ scale: 1 }, { scale: 1.18, offset: 0.2 }, { scale: 1, offset: 0.4 }, { scale: 1 }], ms: 800 },
	shake: { in: [{ scale: 1.7, opacity: 0 }, { scale: 1, opacity: 1 }], live: [{ rotate: '-9deg' }, { rotate: '9deg' }], ms: 130 },
	float: { in: [{ translate: '0 8vh', opacity: 0 }, { translate: '0 0', opacity: 1 }], live: [{ translate: '0 -1.2vh', rotate: '-5deg' }, { translate: '0 1.2vh', rotate: '5deg' }], ms: 1400 },
	spin: { in: [{ scale: 0, rotate: '-200deg' }, { scale: 1, rotate: '0deg' }], live: [{ rotate: '-10deg' }, { rotate: '10deg' }], ms: 1100 },
	swing: { in: [{ rotate: '70deg', opacity: 0 }, { rotate: '0deg', opacity: 1 }], live: [{ rotate: '-14deg' }, { rotate: '14deg' }], ms: 620 },
	slide: { in: [{ translate: '40vw 0', rotate: '18deg' }, { translate: '0 0', rotate: '0deg' }], live: [{ translate: '-0.8vw 0' }, { translate: '0.8vw 0' }], ms: 700 }
};
/** The corners it takes in turn: clear of the middle and of the translation at the foot. */
const SPOTS = ['kx-at-a', 'kx-at-b', 'kx-at-c'];
let spot = 0;

/** Puts `r` on `layer`, and takes it away again. */
export function show(layer: HTMLElement, r: Reaction) {
	const box = document.createElement('div');
	box.className = `kx-react ${SPOTS[spot++ % SPOTS.length]}`;
	const img = new Image();
	img.src = `/emoji3d/${r.emoji}.webp`;
	img.alt = '';
	const said = document.createElement('p');
	said.textContent = r.say;
	box.append(img, said);
	layer.replaceChildren(box);
	const move = MOVES[r.move] ?? MOVES.pop;
	img.animate(move.in, { duration: 520, easing: 'cubic-bezier(.2,.9,.25,1.25)', fill: 'backwards' });
	img.animate(move.live, { duration: move.ms, delay: 520, iterations: Infinity, direction: 'alternate', easing: 'ease-in-out' });
	said.animate([{ opacity: 0, translate: '0 1.5vh' }, { opacity: 1, translate: '0 0' }], { duration: 300, delay: 260, fill: 'backwards', easing: 'ease-out' });
	box.animate([{ opacity: 1 }, { opacity: 0, translate: '0 -4vh', scale: 0.85 }], { duration: 340, delay: 2600, fill: 'forwards', easing: 'ease-in' })
		.finished.then(() => box.remove(), () => {});
}
