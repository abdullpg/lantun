// Self-check for `material.ts`: text on every surface stays readable, in both modes.
import { fillVars, themeVars } from './material.ts';

const lum = (hex: string) =>
	[1, 3, 5]
		.map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
		.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
		.reduce((a, c, i) => a + c * [0.2126, 0.7152, 0.0722][i], 0);
const contrast = (a: string, b: string) => {
	const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
	return (hi + 0.05) / (lo + 0.05);
};
const need = (a: string, b: string, what: string) => {
	if (contrast(a, b) < 4.5) throw new Error(`${what}: ${a} on ${b}`);
};

for (const seed of ['#ff0000', '#ffee00', '#0000ff', '#00aa66', '#808080']) {
	for (const dark of [true, false]) {
		const t = themeVars(seed, dark);
		for (const bg of ['--background', '--card', '--popover']) need(t['--foreground'], t[bg], `${seed} ${bg}`);
		need(t['--primary-foreground'], t['--primary'], `${seed} primary`);
		// The tint sits under the other themes' text: near white in the dark, near black in the light.
		for (const fill of Object.values(fillVars(seed, dark)))
			need(dark ? '#e5e5e5' : '#1f1f1f', fill, `${seed} fill`);
	}
}
if (themeVars('#ff0000', true, false)['--card']) throw new Error('accent only must leave surfaces');
console.log('ok');
