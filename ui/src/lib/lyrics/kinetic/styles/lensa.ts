// Wide Lens: kontras tinggi adaptif di segala sampul lagu dengan ambient backlight besar alami
// di belakang seluruh komposisi (tanpa glow neon sempit) dan ID SVG filter unik anti-bentrok.
import { sectionsOf, writing } from '../core.ts';
import { make, type Room, type Scene } from './common.ts';

const THEMES = [
	{ cls: 'kx-serif-t', inks: ['#ffffff', 'oklch(0.88 0.13 var(--kx-h))', '#f3ede2'], turn: -11, roll: -5 },
	{ cls: 'kx-sans-t', inks: ['#ffffff', 'oklch(0.86 0.14 calc(var(--kx-h) + 38))', '#eae6f2'], turn: 9, roll: -3.5 },
	{ cls: 'kx-deep-t', inks: ['#fff7ea', '#f4c56a', '#ffffff', 'oklch(0.84 0.13 calc(var(--kx-h) - 30))'], turn: -16, roll: -4.5 },
	{ cls: 'kx-serif-t kx-lean-t', inks: ['#ffffff', 'oklch(0.87 0.12 calc(var(--kx-h) + 150))', '#f7f0e6'], turn: 12, roll: -6 }
];

const tiers = (texts: string[]) => {
	const out: string[][] = [];
	for (const text of texts) {
		const last = out[out.length - 1];
		if (last && last.length < 3 && text.length <= 5 && last.join(' ').length + text.length < 11) last.push(text);
		else out.push([text]);
	}
	return out;
};

let smearSeq = 0;

export function lensa({ host, tl, light, calm }: Room): Scene {
	const lens = host.appendChild(make('div', '', 'kx-scope'));
	lens.append(make('i', '', 'kx-soft'), make('i', '', 'kx-sharp'), make('i', '', 'kx-scope-scrim'));
	const glow = lens.appendChild(make('i', '', 'kx-lens-glow'));
	const filterId = `kx-smear-${++smearSeq}`;
	lens.insertAdjacentHTML(
		'beforeend',
		`<svg width="0" height="0" aria-hidden="true"><filter id="${filterId}" x="-50%" width="200%"><feGaussianBlur stdDeviation="24 0"/></filter></svg>`
	);

	let block: HTMLElement | undefined;
	let spans: HTMLElement[] = [];
	let row = -1;
	let part = -1;
	let theme = THEMES[0];
	let shot = 0;

	const aim = () => {
		if (!block) return;
		const out = block.querySelectorAll('p.kx-hit').length;
		if (!out) return;
		const tip = Math.abs(Math.sin((theme.roll * Math.PI) / 180));
		const [bw, bh] = [block.offsetWidth, block.offsetHeight];
		const s = Math.min(1.26, (lens.clientWidth * 0.7) / Math.max(1, bw + bh * tip), (lens.clientHeight * 0.68) / Math.max(1, bh + bw * tip));
		const sway = (shot + out) % 2 ? 1 : 0.62;
		block.style.transform = `translate(-50%, -50%) perspective(120cqw) rotateY(${theme.turn * sway}deg) rotateX(3deg) rotate(${theme.roll}deg) scale(${s})`;
		// Ambient backlight besar di belakang seluruh teks mengikuti orientasi & ukuran komposisi.
		glow.style.transform = `translate(-50%, -50%) rotate(${(theme.roll * 0.6).toFixed(1)}deg) scale(${(0.92 + Math.min(0.28, out * 0.08)).toFixed(3)})`;
	};

	const leave = (old: HTMLElement) => {
		if (calm) return old.remove();
		if (!light) old.style.filter = `url(#${filterId})`;
		old
			.animate([{}, { scale: '1.35 0.94', opacity: 0 }], {
				duration: 240,
				easing: 'cubic-bezier(.5,0,.9,.5)',
				fill: 'forwards'
			})
			.finished.then(() => old.remove(), () => old.remove());
	};

	return {
		show(i) {
			const w = tl.words[Math.max(0, i)];
			if (w.row !== row) {
				const texts = tl.timed ? tl.rows[w.row].map((x) => x.text) : tl.rows[w.row][0].text.split(/\s+/);
				const groups = tiers(texts);
				const next = sectionsOf(tl)[w.row];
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
					p.style.display = 'block';
					const room = lens.clientWidth * 0.6;
					const little = words.join('').length <= 3;
					const grow = little ? 0.65 : Math.max(0.68, Math.min(1.7, room / Math.max(1, p.offsetWidth)));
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
					letter.animate(
						[
							{ opacity: 0, translate: '-0.1em 0', filter: light ? 'none' : 'blur(0.06em)' },
							{ opacity: 1, translate: '0 0', filter: 'blur(0)' }
						],
						{
							duration: 95,
							delay: at.delay + (n * at.lasts) / Math.max(1, letters.length),
							fill: 'backwards'
						}
					)
				);
			});
			aim();
			return i >= 0 ? spans[Math.min(upto, spans.length) - 1] : undefined;
		},
		frame(_dt, bloom = 0) {
			glow.style.opacity = String(0.55 + bloom * 0.3);
		}
	};
}