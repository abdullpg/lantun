// Tiers of heavy type over the song's cover (sharp in one spot, soft round it), after the reference
// videos 20 and 22: each tier its own size and colour, typed letter by letter, the whole block
// smeared away sideways when the next one comes. Face and palette change with the section.
import { sectionsOf, writing } from '../core.ts';
import { make, type Room, type Scene } from './common.ts';

/** `turn` is how far the block is seen from one side, `roll` how it sits, in degrees. */
// Print inks, not neon: the same muted rust/sea/ink the rest of the stage uses, so the cover stays
// the picture and the type reads as laid on it.
const THEMES = [
	{ cls: 'kx-serif-t', inks: ['#274060', '#b3542e', '#1f6f5c'], turn: -12, roll: -7 },
	{ cls: 'kx-sans-t', inks: ['#101418', '#274060', '#8a3033'], turn: 10, roll: -4 },
	{ cls: 'kx-deep-t', inks: ['#f4e9d8', '#e8b04b', '#f4e9d8', '#d97b4f'], turn: -22, roll: -5 },
	{ cls: 'kx-serif-t kx-lean-t', inks: ['#274060', '#b3542e', '#1f6f5c'], turn: 14, roll: -8 }
];

/** Short words travel together; a long one has a tier to itself. */
const tiers = (texts: string[]) => {
	const out: string[][] = [];
	for (const text of texts) {
		const last = out[out.length - 1];
		if (last && last.length < 3 && text.length <= 5 && last.join(' ').length + text.length < 11) last.push(text);
		else out.push([text]);
	}
	return out;
};

export function lensa({ host, tl, calm }: Room): Scene {
	const lens = host.appendChild(make('div', '', 'kx-scope'));
	// The cover twice: soft all over, sharp where the eye is.
	lens.append(make('i', '', 'kx-soft'), make('i', '', 'kx-sharp'));
	lens.insertAdjacentHTML('beforeend', '<svg width="0" height="0" aria-hidden="true"><filter id="kx-smear" x="-50%" width="200%"><feGaussianBlur stdDeviation="38 0"/></filter></svg>');
	let block: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	let part = -1;
	let theme = THEMES[0];
	let shot = 0;

	/** The camera stands back far enough to see the tiers that are out, swinging a little each time. */
	const aim = () => {
		if (!block) return;
		const out = block.querySelectorAll('p.kx-hit').length;
		if (!out) return;
		// The block sits askew, so it takes more room than its sides say.
		const tip = Math.abs(Math.sin((theme.roll * Math.PI) / 180));
		const [bw, bh] = [block.offsetWidth, block.offsetHeight];
		const s = Math.min(1.3, (lens.clientWidth * 0.68) / (bw + bh * tip), (lens.clientHeight * 0.7) / (bh + bw * tip));
		const sway = (shot + out) % 2 ? 1 : 0.6;
		block.style.transform = `translate(-50%, -50%) perspective(120cqw) rotateY(${theme.turn * sway}deg) rotateX(4deg) rotate(${theme.roll}deg) scale(${s})`;
	};

	const leave = (old: HTMLElement) => {
		if (calm) return old.remove();
		old.style.filter = 'url(#kx-smear)';
		old.animate([{}, { scale: '1.5 0.92', opacity: 0 }], { duration: 230, easing: 'cubic-bezier(.5,0,.9,.5)', fill: 'forwards' }).finished.then(
			() => old.remove(),
			() => {}
		);
	};

	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				const texts = tl.timed ? tl.rows[w.row].map((x) => x.text) : tl.rows[w.row][0].text.split(/\s+/);
				const groups = tiers(texts);
				const next = sectionsOf(tl)[w.row];
				// A short line stacks under the one before it; otherwise the camera moves on.
				const stacks = block && w.row === row + 1 && next === part && block.childElementCount + groups.length <= 3;
				row = w.row;
				part = next;
				theme = THEMES[part % THEMES.length];
				lens.dataset.theme = String(part % THEMES.length);
				if (!stacks) {
					if (block) leave(block);
					shot++;
					block = lens.appendChild(make('div', '', `kx-tiers ${theme.cls}`));
				}
				spans = [];
				for (const words of groups) {
					const n = block!.childElementCount;
					const p = block!.appendChild(make('p', ''));
					p.style.color = theme.inks[n % theme.inks.length];
					for (const text of words) {
						const span = make('span', '');
						span.append(...[...text].map((c) => make('i', c)));
						p.append(span, ' ');
						spans.push(span);
					}
					// Each tier is set to about the same width: a lone word grows, a full phrase stays.
					p.style.display = 'block';
					const room = lens.clientWidth * 0.58;
					const little = words.join('').length <= 3;
					const grow = little ? 0.62 : Math.max(0.66, Math.min(1.75, room / Math.max(1, p.offsetWidth)));
					p.style.fontSize = `${grow}em`;
					p.style.display = '';
				}
			}
			const upto = i < 0 ? 0 : tl.timed ? w.n + 1 : spans.length;
			spans.slice(0, upto).forEach((el, k) => {
				if (el.classList.contains('kx-hit')) return;
				el.classList.add('kx-hit');
				el.parentElement!.classList.add('kx-hit');
				if (calm) return;
				const letters = [...el.children] as HTMLElement[];
				const at = writing(spans.map((s) => s.textContent!), k, w.end - w.start, tl.timed);
				letters.forEach((letter, n) =>
					letter.animate([{ opacity: 0, translate: '-0.12em 0', filter: 'blur(0.08em)' }, { opacity: 1, translate: '0 0', filter: 'blur(0)' }], {
						duration: 90,
						delay: at.delay + (n * at.lasts) / letters.length,
						fill: 'backwards'
					})
				);
			});
			aim();
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame() {}
	};
}
