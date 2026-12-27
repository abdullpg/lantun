// node --experimental-strip-types drawertime.check.ts
import { fit, partCue, LAND, PARTS_AT, SLIDE } from './drawertime.ts';

const ok = (v: boolean, msg: string) => {
	if (!v) throw new Error(msg);
};

const { total, cues } = fit([{ delay: 0, duration: SLIDE }, partCue(2), partCue(0), partCue(5)]);
ok(total === partCue(5).delay + partCue(5).duration, 'the last turn sets the length');
for (const c of cues) ok(c.delay + c.duration + c.endDelay === total && c.endDelay >= 0, 'one length');
// Backwards, what arrived last leaves first: its wait from the end is the shortest.
ok(cues[3].endDelay < cues[1].endDelay && cues[1].endDelay < cues[2].endDelay, 'mirrored order');
ok(partCue(0).delay === PARTS_AT && PARTS_AT < LAND && LAND > SLIDE / 2, 'the view arrives with its parts already coming');
ok(fit([]).total === 0, 'nothing to play');
console.log('ok');
