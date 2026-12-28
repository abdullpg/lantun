// node src/lib/lyrics/kinetic/react.check.ts
// @ts-ignore: a check run by node, outside the app's own types.
import { existsSync } from 'node:fs';
import data from './reactions.json' with { type: 'json' };
import { reactor, GAP } from './react.ts';

const eq = (got: unknown, want: unknown) => {
	if (JSON.stringify(got) !== JSON.stringify(want)) throw new Error(`FAIL: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
};

// Every rule names a picture that is there, and has something to say in both languages.
for (const r of data.rules) {
	eq([r.emoji, existsSync(new URL(`../../../../static/emoji3d/${r.emoji}.webp`, import.meta.url))], [r.emoji, true]);
	eq([r.emoji, r.id.length > 0 && r.en.length > 0], [r.emoji, true]);
}
const react = reactor('id');
eq(react('Hujanku,', 1000)?.emoji, 'hujan');
// Too soon for another.
eq(react('cinta', 1000 + GAP - 1), undefined);
eq(react('cinta', 1000 + GAP)?.emoji, 'hati');
// A part of a longer word is not the word.
eq(reactor('en')('barrier', 0), undefined);
// A word that asks for nothing gets nothing, however long it has been.
eq(reactor('en')('zzz', 600_000), undefined);
console.log('kinetic/react.check: ok');
