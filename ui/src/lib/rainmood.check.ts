import { SCALES, bolt, flashAt, govern, hourTint, newGovernor, newStorm, rainbow, rainGain, strikes } from './rainmood.ts';

const ok = (yes: boolean, what: string) => {
	if (!yes) throw new Error(what);
};
ok(rainGain(0, 1, false, true) === 0 && rainGain(60, 1, false, false) === 0, 'silent when off or paused');
ok(rainGain(60, 0.5, true, true) < rainGain(60, 0.5, false, true) * 0.5, 'ducks under vocals');

const storm = newStorm();
let n = 0;
for (let i = 0; i < 300; i++) if (strikes(storm, 0.3, 0.1)) n++;
ok(n === 0, 'no lightning in a steady song');
ok(strikes(storm, 0.9, 0.1), 'a burst strikes');
for (let i = 0; i < 50; i++) strikes(storm, 0.2, 0.1);
ok(!strikes(storm, 0.95, 0.1), 'not twice within 14 s');
let peak = 0;
for (let a = 0; a < 2; a += 0.01) peak = Math.max(peak, flashAt(a));
ok(peak > 0.15 && peak < 0.3 && flashAt(1.5) === 0, 'soft and short');

const [night, noon, dusk] = [hourTint(1), hourTint(12), hourTint(18)];
ok(night[2] > night[0] && noon.join() === '1,1,1' && dusk[0] > dusk[2], 'night blue, noon plain, dusk warm');
for (let h = 0; h < 24; h += 0.5) ok(hourTint(h).every((v) => v > 0.5 && v < 1.2), 'tint in range');

const g = newGovernor();
let scale = 1;
for (let i = 0; i < 50; i++) scale = govern(g, 70, 33);
ok(scale === SCALES[1], 'drops after falling behind');
for (let i = 0; i < 500; i++) scale = govern(g, 70, 33);
ok(scale === SCALES[2], 'and again, no lower than the last');
for (let i = 0; i < 1400; i++) scale = govern(g, 33, 33);
ok(scale === 1, 'recovers');
// A heavy downpour brings its own lightning; drizzle never does.
const sky = newStorm();
ok(!strikes(sky, 0.3, 30, 0.3, () => 0) && strikes(sky, 0.3, 30, 0.9, () => 0), 'storms strike by themselves');
const [trunk, ...forks] = bolt(200, 300, () => 0.3);
ok(trunk.points[0].join() === '200,0' && Math.abs(trunk.points.at(-1)![1] - 300) < 1e-6, 'sky to horizon');
ok(trunk.points.every((p, i) => !i || p[1] >= trunk.points[i - 1][1]), 'it never climbs back');
ok(trunk.points.length > 16 && forks.length === 3 && forks.every((f) => f.width < trunk.width), 'jagged, with thinner forks');
ok(rainbow(12, 0.1) === null && rainbow(22, 0.1) === null && rainbow(16.5, 0.8) === null, 'no bow at noon, at night or in a downpour');
ok(rainbow(16.5, 0.15)!.sun < 40 && rainbow(16.5, 0.15)!.strength > 0.5 && rainbow(7, 0.15)!.x < 0.5, 'low sun and light rain');
console.log('ok');
