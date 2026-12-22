import { verseStart } from './verse.ts';

const eq = (got: unknown, want: unknown, why: string) => {
	if (got !== want) throw new Error(`${why}: ${got} !== ${want}`);
};
const lines = [
	{ time_ms: 5000, text: 'a' },
	{ time_ms: 10000, text: 'b' },
	{ time_ms: 15000, text: '' }
];
const gap = (t: string) => !t;
eq(verseStart(lines, 2, 0, gap), null, 'intro');
eq(verseStart(lines, 12, 0, gap), 10, 'mid line');
eq(verseStart(lines, 20, 0, gap), 10, 'in a break');
eq(verseStart(lines, 12, 500, gap), 10.5, 'nudged timing');
console.log('ok');
