// Self-check for `feel.ts`: node --experimental-strip-types feel.check.ts
import { feelOf, moodOfLines, stickerFor, turnFor, TURNS } from './feel.ts';
import type { Word } from './core.ts';

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const ok = (yes: boolean, what: string) => {
	if (!yes) throw new Error(`FAIL: ${what}`);
};
const eq = (got: unknown, want: unknown) => ok(same(got, want), `got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);

const line = (text: string): Word[] => [{ text, row: 0, n: 0, start: 0, end: 1000, held: false }];

eq(feelOf('Crying,'), 'sedih');
eq(feelOf('sayang!'), 'cinta');
eq(feelOf('table'), '');
// A whole line in one entry is read word by word, and the feeling named most wins.
eq(moodOfLines([line('I love you'), line('cry cry in the night')]), 'sedih');
eq(moodOfLines([line('the table')]), '');

// The same song gets the same stickers, and two sections running differ.
eq(stickerFor('cinta', 2, 7), stickerFor('cinta', 2, 7));
ok(!same(stickerFor('', 0, 3), stickerFor('', 1, 3)), 'two sections running share a sticker');

const calm = { gap: 0, chorus: false, mood: '' as const, speed: 2, section: 0 };
eq(turnFor({ ...calm, gap: 5000, chorus: true }), 'gelap');
eq(turnFor({ ...calm, chorus: true }), 'buka');
eq(turnFor({ ...calm, mood: 'sedih' }), 'tenggelam');
eq(turnFor({ ...calm, speed: 4 }), 'sapu');
ok(turnFor(calm) !== turnFor({ ...calm, section: 1 }), 'the same turn twice running');
// Nothing bobs: no turn moves the picture up or down.
for (const t of Object.values(TURNS))
	for (const frame of [...t.out, ...t.in]) ok(!/translateY|translate\(/.test(String(frame.transform ?? '')), 'a turn that bobs');

console.log('ok');
