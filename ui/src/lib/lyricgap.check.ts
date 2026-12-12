// node src/lib/lyricgap.check.ts
import { breathSecs, dotFill, gapProgress, isGap } from './lyricgap.ts';

const eq = (got: unknown, want: unknown) => {
	if (got !== want) throw new Error(`FAIL: got ${got}, want ${want}`);
};
for (const t of ['', '  ', '♪', '♫ ♫', '🎵']) eq(isGap(t), true);
for (const t of ['a', '♪ la', 'Oh']) eq(isGap(t), false);
eq(gapProgress(1000, 4000, 0), 0);
eq(gapProgress(1000, 4000, 2500), 0.5);
eq(gapProgress(1000, 4000, 9000), 1);
eq(gapProgress(1000, 1000, 500), 1);
eq([0, 1, 2].map((k) => dotFill(0.5, k)).join(), '1,0.5,0');
eq(breathSecs(7800), 2.6);
eq(breathSecs(1000), 1);
console.log('lyricgap.check: ok');
