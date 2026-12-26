import { LIMITS, boxBlur, disturb, drain, halfWidth, kick, newRain, setSolids, step, topAt } from './rain.ts';

let seed = 7;
const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const rain = newRain();
const cover = { key: 'cover', x: 100, y: 300, w: 400, h: 200 };
const weather = { w: 1280, h: 720, pour: 1, size: 1 };
setSolids(rain, [cover], 0.033, rnd);
let most = 0;
for (let i = 0; i < 1800; i++) {
	step(rain, 1 / 30, weather, rnd);
	most = Math.max(most, rain.beads.length);
}
for (const [k, max] of Object.entries(LIMITS)) {
	if (k === 'depth') continue;
	const n = rain[k as Exclude<keyof typeof LIMITS, 'depth'>].length;
	// Drips join the falling ones, so that list may pass its limit by the beads that let go.
	if (n > max + (k === 'falling' ? LIMITS.beads : 0)) throw new Error(`${k}: ${n} not bounded`);
}
if (!most) throw new Error('no water landed on the cover');
// The cover jumps up: its water is thrown into the air, not carried.
rain.splashes = [];
rain.falling = [];
setSolids(rain, [{ ...cover, y: 250 }], 0.033, rnd);
if (rain.beads.length || !rain.falling.some((d) => d.vy < 0)) throw new Error('a jump should toss the water');
// A sung word throws what rests on it.
for (let i = 0; i < 200; i++) step(rain, 1 / 30, weather, rnd);
const before = rain.beads.length;
kick(rain, { x: 100, y: 240, w: 400, h: 20 }, 1, rnd);
if (rain.beads.length >= before) throw new Error('a word should kick the water off');
const round = { key: 'b', x: 0, y: 0, w: 40, h: 40, round: 20 };
if (topAt(round, 20) !== 0 || topAt(round, 0) !== 20) throw new Error('a round top should curve');

const letters = { key: 't', x: 0, y: 100, w: 4, h: 30, ink: { top: [8, 6, -1, 9], bottom: [20, 22, -1, 21] } };
if (topAt(letters, 1.5) !== 106 || topAt(letters, 2.5) !== Infinity) throw new Error('water should follow the ink');
const px = new Uint8ClampedArray(8 * 8 * 4);
px[(3 * 8 + 3) * 4] = 255;
boxBlur(px, 8, 1);
if (!(px[(3 * 8 + 3) * 4] < 80 && px[(3 * 8 + 5) * 4] > 0)) throw new Error('blur does not spread');

const ok = (yes: boolean, what: string) => {
	if (!yes) throw new Error(what);
};
// Too narrow to rain on: only the water under test moves.
const calm = { w: 1, h: 720, pour: 0, size: 1 };
/** One bead on one solid, stepped until it leaves or two seconds pass. */
function follow(solid: Parameters<typeof setSolids>[1][number], at: number, r: number, v = 0) {
	const one = newRain();
	setSolids(one, [solid], 0.033, rnd);
	one.beads.push({ key: solid.key, at, r, under: false, v });
	for (let i = 0; i < 60; i++) {
		step(one, 1 / 30, calm, () => 0.999);
		if (!one.beads.length) break;
	}
	return one;
}
// Over a rounded edge it falls, beside the box, and keeps falling: it never just vanishes.
const tile = { key: 'tile', x: 100, y: 100, w: 200, h: 200, round: 16 };
let off = follow(tile, 194, 5);
ok(!off.beads.length, 'a heavy bead should leave a rounded edge');
ok(off.falling.length === 1 && off.falling[0].x > 300 && off.falling[0].y > 100, 'and fall past it, outside the box');
// A square edge throws it forward: it leaves sideways and arcs down.
off = follow({ ...tile, round: 0 }, 196, 4, 90);
ok(off.falling.length === 1 && (off.falling[0].vx ?? 0) > 0 && off.falling[0].vy > 0, 'a square edge gives a parabola');
// On level ground nothing moves it: it stays where it landed, however long it rains elsewhere.
const rest = follow({ ...tile, round: 0 }, 100, 6);
ok(rest.beads.length === 1 && rest.beads[0].at === 100 && !rest.beads[0].v, 'water at rest stays at rest');
// Two drops that meet keep all their water, and it spreads once it is too tall to stand.
ok(halfWidth(3) === 3 && halfWidth(8) > 8, 'a puddle spreads');
// A puddle reaching past the end drips over it and keeps the rest.
const brim = newRain();
setSolids(brim, [{ ...tile, round: 0 }], 0.033, rnd);
brim.beads.push({ key: 'tile', at: 6, r: 9, under: false });
step(brim, 1 / 30, calm, () => 0.999);
ok(brim.beads.length === 1 && brim.beads[0].r < 9 && brim.falling.length === 1 && brim.falling[0].x < 100, 'it overflows the edge');
// The last letter of a word: rolling off it is a fall too.
off = follow({ key: 'w', x: 100, y: 100, w: 8, h: 20, ink: { top: [2, 3, 4, 5, 6, 7, 8, 9], bottom: new Array(8).fill(18) } }, 7, 3);
ok(!off.beads.length && off.falling.length === 1, 'water leaves the end of a word');
// The text under it changes (a clock ticking): the water drops, it does not disappear.
const swap = newRain();
const digits = { key: 'd', x: 0, y: 100, w: 3, h: 20, ink: { top: [4, 4, 4], bottom: [16, 16, 16] } };
setSolids(swap, [digits], 0.033, rnd);
swap.beads.push({ key: 'd', at: 1, r: 3, under: false });
setSolids(swap, [{ ...digits, ink: { top: [4, -1, 4], bottom: [16, -1, 16] } }], 0.033, rnd);
ok(swap.falling.length === 1, 'changed letters shed their water');
// Falling water reaches a steady speed, bigger drops faster.
const air = newRain();
air.falling.push({ x: 10, y: 0, r: 1.2, vy: 0 }, { x: 20, y: 0, r: 3, vy: 0 });
for (let i = 0; i < 90; i++) step(air, 1 / 30, { ...calm, h: 1e7 }, () => 0.999);
const [small, big] = air.falling;
const before2 = small.vy;
step(air, 1 / 30, { ...calm, h: 1e7 }, () => 0.999);
ok(big.vy > small.vy && Math.abs(air.falling[0].vy - before2) < 2, 'terminal velocity');
// It gathers at the floor.
ok(rain.depth > 1 && rain.depth <= LIMITS.depth, 'water pools and stays bounded');
// The pointer pushes rain aside and flicks water off.
const near = newRain();
near.falling.push({ x: 105, y: 100, r: 2, vy: 500 });
disturb(near, { x: 100, y: 100, vx: 400, vy: 0 }, 720, rnd);
ok((near.falling[0].vx ?? 0) > 0, 'the pointer pushes rain');
// Inertia: a surface snatched away faster than water can follow leaves it behind, and one that
// stops dead after rising flings it on.
const lift = newRain();
const shelf = { key: 's', x: 0, y: 200, w: 200, h: 40 };
setSolids(lift, [shelf], 0.033, rnd);
lift.beads.push({ key: 's', at: 100, r: 4, under: false });
setSolids(lift, [{ ...shelf, y: 214 }], 0.033, rnd);
ok(!lift.beads.length && lift.falling[0].y < 214, 'left behind by a scroll down');
const slow = newRain();
setSolids(slow, [shelf], 0.033, rnd);
slow.beads.push({ key: 's', at: 100, r: 4, under: false });
for (let i = 1; i <= 5; i++) setSolids(slow, [{ ...shelf, y: 200 + i }], 0.033, rnd);
ok(slow.beads.length === 1, 'a gentle glide carries it');
// The same boxes handed over again between two looks are not a stop.
const same = [{ ...shelf, y: 206 }];
setSolids(slow, same, 0.033, rnd);
setSolids(slow, same, 0.033, rnd);
ok(slow.beads.length === 1, 'no jolt from a look that has not happened');
// Rain fills the window as deep as asked, and pulling the plug empties it (Torricelli).
const tank = newRain();
const wet = { w: 800, h: 600, pour: 1, size: 1, fill: 300 };
for (let i = 0; i < 6000; i++) step(tank, 1 / 20, wet, rnd);
ok(tank.depth > 200 && tank.depth <= 300, 'fills toward the level asked for');
drain(tank);
const high = tank.depth;
step(tank, 1 / 20, wet, rnd);
ok(high - tank.depth > 1, 'drains');
for (let i = 0; i < 400 && tank.draining; i++) step(tank, 1 / 20, wet, rnd);
ok(!tank.draining && tank.depth < 2, 'empties, then stops draining');
// Drops left on level ground swell in the rain, run together, and one grows too heavy to stay.
const ledge = newRain();
const flat = { key: 'f', x: 100, y: 300, w: 120, h: 80 };
setSolids(ledge, [flat], 0.033, rnd);
for (const at of [20, 34, 48, 62, 76, 90]) ledge.beads.push({ key: 'f', at, r: 2.5, under: false });
const rainy = { w: 1, h: 720, pour: 1, size: 1 };
let biggest = 0;
let fewest = 6;
let fell = 0;
for (let i = 0; i < 30 * 90; i++) {
	ledge.falling.length = 0;
	step(ledge, 1 / 30, rainy, () => 0.999);
	fell += ledge.falling.length;
	fewest = Math.min(fewest, ledge.beads.length);
	for (const b of ledge.beads) biggest = Math.max(biggest, b.r);
}
ok(fewest < 3 && biggest > 7, `they merge into a big one (${fewest}, ${biggest.toFixed(1)})`);
ok(fell > 0, 'and water leaves the ledge by itself');
// On a line it cannot stand: it hangs underneath, swells, and drips, keeping a little.
const wire = newRain();
const line = { key: 'l', x: 0, y: 100, w: 200, h: 5 };
setSolids(wire, [line], 0.033, rnd);
wire.beads.push({ key: 'l', at: 100, r: 3.6, under: false });
let drips = 0;
for (let i = 0; i < 30 * 20; i++) {
	wire.falling.length = 0;
	step(wire, 1 / 30, rainy, () => 0.999);
	drips += wire.falling.length;
}
ok(wire.beads[0]?.under && wire.beads[0].r < 4.2 && drips >= 1, 'it hangs and drips');
// On a moving line the water rolls down into the dip.
const running = newRain();
const dip = { key: 'w', x: 0, y: 100, w: 200, h: 5, lift: (x: number) => -5 * Math.exp(-(((x - 120) / 20) ** 2)) };
setSolids(running, [dip], 0.033, rnd);
running.beads.push({ key: 'w', at: 104, r: 3, under: false });
for (let i = 0; i < 90; i++) step(running, 1 / 30, calm, () => 0.999);
ok(running.beads.length === 1 && Math.abs(running.beads[0].at - 120) < 5, `it settles in the dip (${running.beads[0]?.at.toFixed(1)})`);
// Rain lands on the water as it lies, waves and all, and the ring rides it.
const sea = newRain();
sea.depth = 100;
const lie = (x: number) => (x < 400 ? 640 : 600);
sea.falling.push({ x: 100, y: 630, r: 2, vy: 900 }, { x: 500, y: 590, r: 2, vy: 900 });
step(sea, 1 / 60, { w: 800, h: 720, pour: 0, size: 1, fill: 100, surface: lie }, () => 0.999);
ok(sea.ripples.map((r) => r.y).join() === '640,600', 'rings on the surface, not on a level line');
console.log('ok');
