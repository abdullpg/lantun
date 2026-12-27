// node src/lib/lyrics/kinetic/react.check.ts
// @ts-ignore: a check run by node, outside the app's own types.
import { existsSync } from 'node:fs';
import data from './reactions.json' with { type: 'json' };
import { reactor, GAP, IDLE } from './react.ts';

const eq = (got: unknown, want: unknown) => {
	if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`FAIL: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
};

// Every rule names a picture that is there, and has something to say in both languages.
for (const r of [...data.rules, ...data.idle]) {
	eq([r.emoji, existsSync(new URL(`../../../../static/emoji3d/${r.emoji}.webp`, import.meta.url))], [r.emoji, true]);
	eq([r.emoji, r.id.length > 0 && r.en.length > 0], [r.emoji, true]);
}
const react = reactor('id');
eq(react('Hujanku,', 1000, false)?.emoji, 'hujan');
// Too soon for another.
eq(react('cinta', 1000 + GAP - 1, false), undefined);
eq(react('cinta', 1000 + GAP, false)?.emoji, 'hati');
// A part of a longer word is not the word.
eq(reactor('en')('barrier', 0, false), undefined);
// Nothing to answer for a long while: a passing one, at the end of a line only.
const quiet = reactor('en');
eq(quiet('zzz', IDLE, false), undefined);
eq(quiet('zzz', IDLE, true)?.emoji, data.idle[0].emoji);
console.log('kinetic/react.check: ok');
