import { LIMITS, boxBlur, kick, newRain, setSolids, step, topAt } from './rain.ts';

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
	const n = rain[k as keyof typeof LIMITS].length;
	// Drips join the falling ones, so that list may pass its limit by the beads that let go.
	if (n > max + (k === 'falling' ? LIMITS.beads : 0)) throw new Error(`${k}: ${n} not bounded`);
}
if (!most) throw new Error('no water landed on the cover');
if (!rain.beads.some((b) => b.under)) throw new Error('nothing ran over the edge');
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
console.log('ok');
