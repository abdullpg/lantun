// Self-check for `lyricmotion.ts`: `node --experimental-strip-types ui/src/lib/lyrics/lyricmotion.check.ts`
import { clockAt, estimateWords, glowing, letters, reanchor, restingTop, lineFocus, slideBy, scrollMs, sweep, wordsOf } from './lyricmotion.ts';

function ok(cond: boolean, what: string) {
	if (!cond) throw new Error(`broken: ${what}`);
}

const w = { text: 'glow ', start_ms: 1000, end_ms: 1400 };
ok(sweep(w, 0) === sweep(w, 999), 'before its time a word is one string, so it is not rewritten');
ok(sweep(w, 1400) === sweep(w, 9000), 'after its time too');
ok(sweep(w, 1000) === sweep(w, 0), 'at its start nothing is lit yet');
ok(sweep(w, 1200).endsWith('var(--foreground) 40.0%,color-mix(in oklab, var(--foreground) 52%, var(--background)) 60.0%)'), 'half way, the soft edge is in the middle');
ok(sweep({ ...w, end_ms: 1000 }, 1000) === sweep(w, 9000), 'a word with no length is lit once reached');

const note = { text: 'night', start_ms: 0, end_ms: 1500 };
const last = { text: 't', start_ms: 1200, end_ms: 1500 };
ok(!glowing(last, note, 1199), 'a letter not reached has no glow');
ok(glowing(last, note, 1200) && glowing(last, note, 1649), 'glows once reached, a moment past the note');
ok(glowing({ ...last, start_ms: 0, end_ms: 300 }, note, 1400), 'a first letter holds its glow to the end');
ok(!glowing(last, note, 1650), 'then the whole note lets go');

ok(letters(w) === null, 'a short word lights whole');
const held = letters({ text: 'night ', start_ms: 0, end_ms: 1500 })!;
ok(held.map((l) => l.text).join('') === 'night', 'a held word splits into its letters, gap dropped');
ok(held[0].start_ms === 0 && held[4].end_ms === 1500, 'the letters share the word time end to end');
ok(held[1].start_ms === held[0].end_ms, 'with no holes between them');
ok(letters({ text: 'café', start_ms: 0, end_ms: 2000 })!.length === 4, 'an accent stays on its letter');
ok(letters({ text: 'नमस्ते', start_ms: 0, end_ms: 2000 }) === null, 'a joined script lights whole');
ok(letters({ text: 'a', start_ms: 0, end_ms: 2000 }) === null, 'one letter has nothing to split');
ok(letters({ text: 'supercalifragilistic', start_ms: 0, end_ms: 3000 }) === null, 'too many letters');

ok(scrollMs(0, false) === scrollMs(0, true), 'the line scrolled to has one time');
ok(scrollMs(-1, true) < scrollMs(0, false), 'a line ahead of the motion arrives first');
ok(scrollMs(1, false) > scrollMs(0, false), 'a trailing line arrives later');
ok(scrollMs(5, false) > scrollMs(2, false), 'and later the further back it is');
ok(scrollMs(-9, true) === scrollMs(-6, true), 'the lead stops growing');

ok(wordsOf('hello world').join(',') === 'hello,world', 'splits on whitespace');
ok(wordsOf('  extra   space  ').join(',') === 'extra,space', 'runs of whitespace collapse, edges trimmed');
ok(wordsOf('alone').length === 1, 'a single word is one entry');
ok(wordsOf('').length === 0, 'an empty line has no words');
// One line, sliding with the singer.
const two = [{ text: 'ab ', start_ms: 0, end_ms: 100 }, { text: 'cde', start_ms: 100, end_ms: 200 }];
ok(lineFocus(two, 0) === 0 && lineFocus(two, 200) === 1 && lineFocus(two, 100) === 0.5, 'focus goes by letters');
ok(slideBy(0.5, 100, 200) === 0, 'a line that fits does not move');
ok(slideBy(0, 500, 200) === 0 && slideBy(0.5, 500, 200) === 150 && slideBy(1, 500, 200) === 300, 'the sung point stays in the middle, never past an end');
console.log('ok');

const timed = [{ time_ms: 1000 }, { time_ms: 3000 }];
const est = estimateWords(timed, 0, 'losing my mind');
ok(est.map((e) => e.text).join('') === 'losing my mind', 'estimated words read as the line');
ok(est[0].start_ms === 1000 && est[2].end_ms <= 3000, 'and stay inside it');
ok(est[1].start_ms === est[0].end_ms, 'with no holes');
ok(estimateWords([{}], 0, 'plain').length === 0, 'an untimed line gets none');

const a = reanchor(undefined, 10, 0, 1);
ok(reanchor(a, 10.3, 250, 1) === a, 'tick jitter keeps the anchor');
ok(reanchor(a, 42, 250, 1) !== a, 'a seek re-anchors');
ok(reanchor(a, 10.25, 250, 0.5) !== a, 'so does a speed change');
ok(clockAt(a, 500) === 10.5, 'the clock runs on from the anchor');

// Opening the lyrics on line 40 of 80 (40px lines, a 600px view) rests there at once, not at the top.
ok(restingTop(40 * 40, 40, 600, 80 * 40 + 330) === 40 * 40 + 20 - 600 * 0.46, 'a line mid-song sits in the middle');
ok(restingTop(1600, 120, 600, 3530) === 1600 + 60 - 600 * 0.46, 'three lines sung together are centred as one block');
ok(restingTop(1600, 500, 600, 3530) === 1600 + 500 - 600 * 0.9, 'a block too tall to centre keeps its newest line whole');
ok(restingTop(40, 40, 600, 3530) === 0, 'the opening lines stay at the top');
ok(restingTop(79 * 40, 40, 600, 3200) === 2600, 'the last lines stop where the content ends');
ok(restingTop(400, 40, 600, 300) === 0, 'content shorter than the view never scrolls');
