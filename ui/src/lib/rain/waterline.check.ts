import { heightAt, newWater, poke, still, stepWater } from './waterline.ts';

const ok = (yes: boolean, what: string) => {
	if (!yes) throw new Error(what);
};
const run = (w: ReturnType<typeof newWater>, seconds: number) => {
	for (let t = 0; t < seconds; t += 1 / 60) stepWater(w, 1 / 60);
};

const w = newWater(600, { c: 100, damping: 0.8 });
poke(w, 300, -60);
ok(!still(w), 'a touch moves it');
run(w, 1);
// One second at 100 px/s: the two waves stand 100 px either side, the far water untouched.
ok(Math.abs(heightAt(w, 200)) > 0.05 && Math.abs(heightAt(w, 400)) > 0.05, 'waves travel both ways');
ok(Math.abs(heightAt(w, 200) - heightAt(w, 400)) < 1e-3, 'alike');
ok(Math.abs(heightAt(w, 40)) < 0.05, 'not faster than the wave speed');
run(w, 20);
ok(still(w) && [...w.u].every(Number.isFinite), 'dies away without blowing up');

// A bobbing float sends waves out; taking it away leaves them to travel on and fade.
const f = newWater(300, { c: 80, beach: 10 });
for (let i = 0; i < 180; i++) stepWater(f, 1 / 60, { x: 200, height: 2.8 * Math.sin((i / 60) * 14) });
ok(Math.abs(heightAt(f, 200)) <= 2.8001 && !still(f), 'held at the float');
let most = 0;
for (let x = 40; x < 180; x += 3) most = Math.max(most, Math.abs(heightAt(f, x)));
ok(most > 0.5 && most < 6, 'the wake is visible and bounded');
run(f, 12);
ok(still(f), 'calm once the float is gone');
// Drag evens out jagged ripples and leaves long ones be.
const jag = (viscosity: number) => {
	const w = newWater(300, { viscosity });
	for (let x = 20; x < 280; x += 17) poke(w, x, x % 2 ? -30 : 30);
	run(w, 1);
	let sum = 0;
	for (let i = 1; i < w.u.length - 1; i++) sum += Math.abs(w.u[i - 1] - 2 * w.u[i] + w.u[i + 1]);
	return sum;
};
ok(jag(12) < jag(0) / 2, 'short ripples die first');
console.log('ok');
