// node src/lib/lyrics/kinetic/core.check.ts
import { gentle, peak, handheld, chorusOf, indexAt, lookFor, sectionsOf, stressed, Spring, timeline, poseOf, drawOut, hueOf, screenOf, fitting, moodOf, shapeOf, shotOf, writing } from './core.ts';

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

// The pen keeps the singer's time: a timed word inside its own, an untimed line through in order.
eq(writing(['pulang'], 0, 400, true), { delay: 0, lasts: 340 });
eq(writing(['lama'], 0, 9000, true), { delay: 0, lasts: 1600 });
eq(writing(['aku', 'pulang'], 1, 3000, false), { delay: 390, lasts: 780 });
eq(writing(['ab', 'cd'], 1, 200, false), { delay: 70, lasts: 70 });

eq([...chorusOf(['verseone', 'comehome', 'staywithme', 'versetwo', 'comehome', 'staywithme'])], [1, 2, 4, 5]);
eq([...chorusOf(['yeahyeah', 'verseone', 'yeahyeah'])], []);

// Four lines in five sit at an angle.
eq(Array.from({ length: 10 }, (_, r) => poseOf(r)[0]).filter(Boolean).length, 8);
eq([drawOut('forever', 3), drawOut('sayang', 2), drawOut('mmm', 4)], ['foreveeeer', 'sayaaang', 'mmm']);
eq([hueOf('#ff0000'), hueOf('#0000ff'), hueOf('#808080'), hueOf('red')], [29, 264, null, null]);

// Without word times a line is one entry, and only the line-setting styles draw it.
const lined = timeline([{ time_ms: 0, end_time_ms: 3000, text: 'satu dua tiga' }, { time_ms: 3000, text: 'empat lima' }]);
eq([lined.timed, lined.words.map((w) => w.text)], [false, ['satu dua tiga', 'empat lima']]);
eq([lookFor('pop', 0, lined), lookFor('halaman', 0, lined)], ['editorial', 'halaman']);
eq(fitting(lined.rows, false).includes(lookFor('auto', 0, lined)), true);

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
eq(['pop', 'brat', 'denyut', 'stiker', 'blok', 'lensa', 'sorot', 'cetak', 'strip', 'tipo', 'bentuk'].includes(lookFor('auto', 3, { ...quick, chorus: new Set([3]) })), true);
// Sections: three to six lines each, shared out evenly; cut at a long break and around the chorus.
const sizes = (at: number[]) => at.reduce((n, p) => ((n[p] = (n[p] ?? 0) + 1), n), [] as number[]);
eq(sizes(sectionsOf(quick)), [6, 5, 5]);
// A pause cuts only once the passage has had its three lines.
const breathed = sung(2000);
for (const at of [2, 5]) for (const x of breathed.rows.slice(at).flat()) [x.start, x.end] = [x.start + 2000, x.end + 2000];
eq(sectionsOf(breathed).slice(0, 7), [0, 0, 0, 0, 0, 1, 1]);
eq(sectionsOf({ ...quick, chorus: new Set([2, 3]) }).slice(0, 6), [0, 0, 0, 0, 1, 1]);
// A chorus twelve lines long still changes picture inside it.
const refrain = { ...quick, chorus: new Set(Array.from({ length: 12 }, (_, i) => i)) };
eq(lookFor('auto', 0, refrain) === lookFor('auto', 6, refrain), false);
const rest = sung(2000);
for (const x of rest.rows.slice(3).flat()) [x.start, x.end] = [x.start + 8000, x.end + 8000];
eq(sectionsOf(rest).slice(0, 5), [0, 0, 0, 1, 1]);
// The first line of each section.
const heads = (tl: { rows: unknown[] } & Parameters<typeof sectionsOf>[0]) => sectionsOf(tl).flatMap((p, i, all) => (p === all[i - 1] ? [] : [i]));
// Automatic: the first sixteen sections, and not one look comes twice; the same song is planned the same way.
const long = (word: string) =>
	timeline(Array.from({ length: 128 }, (_, i) => ({
		time_ms: i * 2500,
		end_time_ms: (i + 1) * 2500,
		text: `${word} a b c ${i}`,
		words: [word, 'a', 'b', 'c', `${i}`].map((text, k) => ({ text: `${text} `, start_ms: i * 2500 + k * 500, end_ms: i * 2500 + (k + 1) * 500 }))
	})));
const planned = (tl: ReturnType<typeof long>) => heads(tl).slice(0, 16).map((row) => lookFor('auto', row, tl));
eq(new Set(planned(long('satu'))).size, 16);
eq(planned(long('satu')), planned(long('satu')));
// Other songs open with other looks, and between them every one gets its turn.
const songs = Array.from({ length: 30 }, (_, i) => planned(long(`lagu${i}`)));
eq(new Set(songs.map((p) => p[0])).size > 6, true);
eq(new Set(songs.flat()).size, fitting(long('satu').rows.slice(0, 8), true).length);
// Automatic reads the lines: fast ones are set in a look that keeps up.
const fast = sung(1200);
eq([0, 9].every((r) => fitting(fast.rows.slice(r, r + 8), true).includes(lookFor('auto', r, fast))), true);
// A mark goes to one word a section at most: the longest held, never a short one.
const slow = sung(9000);
eq(stressed(quick).size, 0);
eq([...stressed(slow)].map((x) => x.row), heads(slow));
const big = sung(2000).rows.slice(0, 4).map((r) => r.map((x) => ({ ...x, text: 'mempertanggungjawabkan' })));
eq(fitting(big, true).some((s) => s === 'putar' || s === 'kolase'), false);

// What a section is about picks its look, whatever the turn-taking would have.
const about = (text: string) => timeline([{ time_ms: 0, end_time_ms: 3000, text }]);
eq(moodOf(about('angkat telepon dan baca pesan di malam ini').rows), ['ketik', 'layar', 'gelombang', 'senja', 'angkasa']);
// And the shape of the lines: one word again and again, or very few to a line.
eq(shapeOf(about('pergi pergi pergi saja').rows), ['cetak', 'blok']);
eq(shapeOf(about('tetap di').rows), ['balon', 'angkasa']);
eq(shapeOf(about('satu dua tiga empat lima').rows), []);
// `denyut` picks a shot by the line, and never the one it just showed.
eq(['out of time', 'around around', 'oh ohhh', 'head', 'satu dua tiga empat lima enam tujuh'].map((t) => shotOf(t.split(' '), 0)), ['jam', 'ombak', 'orbit', 'satu', 'jalan']);
eq([shotOf(['waktu'], 0, 'jam') === 'jam', shotOf(['satu', 'dua', 'tiga'], 0, 'lingkar')], [false, 'jalan']);
eq(moodOf(about('satu dua tiga').rows), []);
eq([lookFor('auto', 0, about('baca pesan dari telepon')), lookFor('auto', 0, about('ombak di laut'))], ['layar', 'gelombang']);

eq([0, 1, 2, 3].map(screenOf), ['cari', 'obrolan', 'kunci', 'cari']);

// Two singers at once, a background shout and a note held over the next line: the stage keeps one
// line at a time in order, the rest stand beside it.
const w = (text: string, start_ms: number, end_ms: number, bg = false) => ({ text, start_ms, end_ms, bg });
const duet = timeline([
	{ time_ms: 0, text: 'aku (hei) di sini', agent: 'v1', words: [w('aku ', 0, 400), w('(hei)', 200, 700, true), w('di ', 500, 800), w('sini', 900, 3000)] },
	{ time_ms: 600, text: 'kamu juga', agent: 'v2', words: [w('kamu ', 600, 1000), w('juga', 1100, 1500)] },
	{ time_ms: 2000, text: 'lalu pergi', agent: 'v1', words: [w('lalu ', 2000, 2400), w('pergi', 2500, 3200)] }
]);
eq(duet.words.map((x) => x.text), ['aku', 'di', 'sini', 'lalu', 'pergi']);
eq(duet.words.every((x, i, all) => !i || all[i - 1].start <= x.start), true);
eq(duet.asides.map((a) => [a.words.map((x) => x.text).join(' '), a.start, a.end, a.far]), [
	['(hei)', 200, 700, false],
	['kamu juga', 600, 1500, true],
	['aku di sini', 2000, 3000, false]
]);
// Untimed lines that share a cue.
const shared = timeline([{ time_ms: 0, text: 'satu' }, { time_ms: 0, text: 'dua' }, { time_ms: 5000, text: 'tiga' }]);
eq([shared.words.map((x) => x.text), shared.asides.map((a) => [a.words[0].text, a.end])], [['satu', 'tiga'], [['dua', 5000]]]);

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

// A slow song gets no loud look, a quick one or a happy one still does.
const ballad = sung(6000);
eq([gentle(ballad), gentle(sung(2000))], [true, false]);
const looks = (t: typeof ballad) => new Set(t.rows.map((_, r) => lookFor('auto', r, { ...t, chorus: new Set([3, 4, 5]) })));
const loud = ['pop', 'brat', 'stiker', 'denyut', 'blok', 'cetak', 'balon', 'bentuk', 'tipo', 'lensa', 'ketik', 'bunga'] as const;
eq(loud.filter((s) => looks(ballad).has(s)), []);
const cheer = { ...ballad, rows: ballad.rows.map((r) => r.map((x) => ({ ...x, text: 'party' }))) };
eq(gentle(cheer), false);

// The hand holding the camera stays small and never jumps.
for (let t = 0; t < 600; t += 1 / 30) {
	const [x, roll] = handheld(t);
	if (Math.abs(x) > 0.52 || Math.abs(roll) > 0.26 || Math.abs(handheld(t + 1 / 30)[0] - x) > 0.03) throw new Error(`handheld at ${t}`);
}

// The held word wins over the longer one; small words never do by length.
const held = (ms: number[]) => ms.map((d, k) => ({ start: k * 2000, end: k * 2000 + d }));
if (peak(['and', 'love', 'everything'], held([200, 1400, 200])) !== 1) throw new Error('peak: held');
if (peak(['that', 'me', 'sun']) !== 2) throw new Error('peak: small');
