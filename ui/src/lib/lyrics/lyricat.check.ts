// Run with the other checks: `npm test`.
import { chorusSpans, hotSpans, lyricAt } from './lyricat.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(what);
}

const lines = [
	{ time_ms: 1000, text: 'satu', end_time_ms: 2000, words: [{ text: 'satu', start_ms: 1000, end_ms: 2000 }] },
	{ time_ms: 8000, text: 'dua', romanized: 'two' },
	{ time_ms: 10000, text: 'tiga' }
];

ok(lyricAt(lines, 500)!.text === '', 'before the first line nothing is sung');
ok(lyricAt(lines, 1500)!.words![0].text === 'satu', 'a word-timed line brings its words');
ok(lyricAt(lines, 3000)!.text === 'satu', 'a line stays a moment after its end');
ok(lyricAt(lines, 5000)!.text === '', 'then the gap is a gap');
ok(lyricAt(lines, 9000)!.done === 0.5, 'a line-timed line reports how far in');
ok(lyricAt(lines, 9000, true)!.text === 'two', 'romanized when asked');
ok(lyricAt([], 1000) === null, 'no lines, nothing to say');

const song = ['verse one here', 'hold me closer', 'never let me go', 'verse two here', 'hold me closer', 'never let me go'].map(
	(text, i) => ({ time_ms: i * 2000, text })
);
const spans = chorusSpans(song);
ok(spans.length === 2 && spans[0][0] === 2000 && spans[0][1] === 6000 && spans[1][0] === 8000, 'a block said twice is the chorus');
ok(chorusSpans(lines).length === 0, 'nothing repeated, no chorus');

// 100 slices of 2 s: a replayed opening, and a favourite part from 100 to 120 s.
const slices = Array.from({ length: 100 }, (_, i): [number, number, number] => [i * 2000, 2000, i < 4 ? 1 : i >= 50 && i < 60 ? 0.7 : 0.1]);
const hot = hotSpans(slices);
ok(hot.length === 1 && hot[0][0] === 100000 && hot[0][1] === 120000, 'the favourite part, not the opening');
ok(hotSpans(slices.map(([a, b]): [number, number, number] => [a, b, 0.5])).length === 0, 'a flat graph marks nothing');
ok(hotSpans([]).length === 0, 'no graph, no marks');
console.log('ok');
