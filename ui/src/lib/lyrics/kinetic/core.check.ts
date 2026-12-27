// node src/lib/lyrics/kinetic/core.check.ts
import { chorusOf, indexAt, lookFor, Spring, timeline } from './core.ts';

const eq = (got: unknown, want: unknown) => {
	if (JSON.stringify(got) !== JSON.stringify(want))
		throw new Error(`FAIL: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
};

const line = (time_ms: number, text: string) => ({
	time_ms,
	text,
	words: text.split(' ').map((w, i) => ({ text: `${w} `, start_ms: time_ms + i * 300, end_ms: time_ms + (i + 1) * 300 }))
});
const tl = timeline([line(1000, 'satu dua tiga'), line(4000, '♪'), line(6000, 'empat lima'), { text: 'untimed' }]);
eq(tl.rows.length, 2); // a break and an untimed line are not rows
eq(tl.words.map((w) => w.text), ['satu', 'dua', 'tiga', 'empat', 'lima']);
eq([tl.words[0].start, tl.words[3].start, tl.words[3].row, tl.words[3].n], [1000, 6000, 1, 0]);

// Syllables of one word are one word.
const syl = timeline([
	{ time_ms: 0, text: 'pulang', words: [{ text: 'pu', start_ms: 0, end_ms: 100 }, { text: 'lang ', start_ms: 100, end_ms: 300 }] }
]);
eq(syl.words.map((w) => [w.text, w.start, w.end]), [['pulang', 0, 300]]);

eq(indexAt(tl.words, 999), -1);
eq(indexAt(tl.words, 1000), 0);
eq(indexAt(tl.words, 99999), 4);

eq([...chorusOf(['verseone', 'comehome', 'staywithme', 'versetwo', 'comehome', 'staywithme'])], [1, 2, 4, 5]);
eq([...chorusOf(['yeahyeah', 'verseone', 'yeahyeah'])], []);

// Without word times a line is one entry, and only the line-setting styles draw it.
const lined = timeline([{ time_ms: 0, end_time_ms: 3000, text: 'satu dua tiga' }, { time_ms: 3000, text: 'empat lima' }]);
eq([lined.timed, lined.words.map((w) => w.text)], [false, ['satu dua tiga', 'empat lima']]);
eq([lookFor('pop', 0, lined), lookFor('halaman', 0, lined), lookFor('auto', 0, lined)], ['editorial', 'halaman', 'editorial']);

// Sixteen lines of five words: `ms` long each, so fast or slow.
const sung = (ms: number) =>
	timeline(
		Array.from({ length: 16 }, (_, i) => ({
			time_ms: i * ms,
			end_time_ms: (i + 1) * ms,
			text: `satu dua tiga empat ${i}`,
			words: `satu dua tiga empat ${i}`.split(' ').map((text, k) => ({ text: `${text} `, start_ms: i * ms + (k * ms) / 6, end_ms: i * ms + ((k + 1) * ms) / 6 }))
		}))
	);
const quick = sung(2000);
eq(lookFor('halaman', 0, quick), 'halaman');
eq(lookFor('auto', 2, { ...quick, chorus: new Set([2]) }), 'pop');
eq([0, 4, 8, 12].map((r) => lookFor('auto', r, quick)), ['terowongan', 'editorial', 'paragraf', 'halaman']);
eq(lookFor('auto', 0, sung(6000)), 'tulisan');

// A first move and a long one arrive at once; a short one travels.
const column = new Spring(0);
column.follow(-900, 500);
eq(column.x, -900);
column.follow(-960, 500);
eq(column.x, -900);
column.follow(-2000, 500, 0, true);
eq(column.x, -2000);

// Same place after a second at 30 and at 60 frames, a little past the target on the way.
const run = (fps: number) => {
	const s = new Spring(0);
	s.aim(100);
	let most = 0;
	for (let i = 0; i < fps; i++) most = Math.max(most, s.step(1 / fps));
	return { end: Math.round(s.x), over: most > 101 && most < 110 };
};
eq(run(30), { end: 100, over: true });
eq(run(60), { end: 100, over: true });
const late = new Spring(0);
late.aim(10, 0.1);
late.step(0.05);
eq(late.x, 0);
console.log('kinetic/core.check: ok');
