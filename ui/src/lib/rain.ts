// Rain on a window, as numbers: drops on the glass, rain falling in front of it, and the water that
// lands on whatever is solid there (covers, buttons, lines of lyrics). Units are CSS pixels, so the
// render resolution changes nothing here. RainGlass.svelte draws it.

export interface Solid {
	/** Stays the same while the thing moves, so the water on it moves with it. */
	key: unknown;
	x: number;
	y: number;
	w: number;
	h: number;
	/** Corner radius: water meets the curve, not the box. */
	round?: number;
	/** Text: the highest and lowest inked pixel of every column, from `y`; -1 where there is none. */
	ink?: { top: ArrayLike<number>; bottom: ArrayLike<number> };
}
const column = (s: Solid, x: number) => Math.min(s.ink!.top.length - 1, Math.max(0, Math.floor(x - s.x)));
/** Where water hangs under a solid at `x`. */
export function bottomAt(s: Solid, x: number): number {
	if (!s.ink) return s.y + s.h;
	const v = s.ink.bottom[column(s, x)];
	return v < 0 ? Infinity : s.y + v;
}
/** A ring where a drop or a word struck water. */
export interface Ripple {
	x: number;
	y: number;
	age: number;
}
export interface Drop {
	x: number;
	y: number;
	r: number;
	vy: number;
}
/** Water clinging to a solid's edge: `at` pixels from its left. */
export interface Bead {
	key: unknown;
	at: number;
	r: number;
	under: boolean;
}
export interface Splash {
	x: number;
	y: number;
	vx: number;
	vy: number;
	life: number;
}
export interface Rain {
	/** On the glass, behind everything; a small one sticks, a heavy one slides. */
	glass: Drop[];
	/** In the air, in front. */
	falling: Drop[];
	beads: Bead[];
	splashes: Splash[];
	ripples: Ripple[];
	solids: Map<unknown, Solid>;
	/** Fractions of a drop still owed by the spawn rates. */
	due: [number, number];
}
export const newRain = (): Rain => ({
	glass: [],
	falling: [],
	beads: [],
	splashes: [],
	ripples: [],
	solids: new Map(),
	due: [0, 0]
});

export const LIMITS = { glass: 520, falling: 240, beads: 320, splashes: 600, ripples: 70 };
/** A glass drop heavier than this lets go and runs. */
export const RUNS = 9.5;

type Random = () => number;

function splash(rain: Rain, x: number, y: number, n: number, up: number, rnd: Random) {
	for (let i = 0; i < n && rain.splashes.length < LIMITS.splashes; i++)
		rain.splashes.push({
			x,
			y,
			vx: (rnd() - 0.5) * 160,
			vy: -rnd() * up - 20,
			life: 0.25 + rnd() * 0.3
		});
}

/** Where the top of a solid is at `x`: its rounded corners fall away. */
export function topAt(s: Solid, x: number): number {
	if (s.ink) {
		const v = s.ink.top[column(s, x)];
		return v < 0 ? Infinity : s.y + v;
	}
	const r = Math.min(s.round ?? 0, s.w / 2, s.h / 2);
	const into = Math.max(0, r - Math.min(x - s.x, s.x + s.w - x));
	return s.y + r - Math.sqrt(Math.max(0, r * r - into * into));
}

function ripple(rain: Rain, x: number, y: number) {
	if (rain.ripples.length < LIMITS.ripples) rain.ripples.push({ x, y, age: 0 });
}

/** Water thrown off: it flies as a real drop, so it can land on what is below. */
function throwOff(rain: Rain, x: number, y: number, r: number, vy: number) {
	if (rain.falling.length < LIMITS.falling + LIMITS.beads) rain.falling.push({ x, y, r, vy });
}

/** The solids as they are now, `dt` seconds after the last look. A solid that rises (a line gliding
 *  on, a word popping, a music bar) tosses its water by how fast it went; one that leaves drops it. */
export function setSolids(rain: Rain, solids: Solid[], dt = 0.033, rnd: Random = Math.random): void {
	const next = new Map(solids.map((s) => [s.key, s]));
	rain.beads = rain.beads.filter((b) => {
		const was = rain.solids.get(b.key);
		if (!was) return false;
		const is = next.get(b.key);
		const x = was.x + b.at;
		const y = b.under ? bottomAt(was, x) : topAt(was, x);
		if (!Number.isFinite(y)) return false;
		if (!is) {
			throwOff(rain, x, y, b.r * 0.8, 20);
			return false;
		}
		const rose = was.y - is.y;
		if (Math.abs(was.x - is.x) < 40 && (rose < 1.5 || rnd() > rose / 10)) return true;
		splash(rain, x, y, 2, 120, rnd);
		throwOff(rain, x, y - 2, b.r * 0.8, -Math.min(420, (Math.max(0, rose) / dt) * 0.5));
		return false;
	});
	rain.solids = next;
}

/** A sung word strikes the water on it and around it: what clings jumps, spray flies, drops on the
 *  glass nearby are shaken loose. */
export function kick(rain: Rain, box: { x: number; y: number; w: number; h: number }, force = 1, rnd: Random = Math.random): void {
	const cx = box.x + box.w / 2;
	const cy = box.y + box.h / 2;
	const reach = Math.max(70, box.w) * force;
	rain.beads = rain.beads.filter((b) => {
		const s = rain.solids.get(b.key);
		if (!s) return false;
		const x = s.x + b.at;
		const y = b.under ? bottomAt(s, x) : topAt(s, x);
		if (!Number.isFinite(y) || Math.hypot(x - cx, (y - cy) * 2) > reach) return true;
		throwOff(rain, x, y - 2, b.r * 0.8, -(140 + rnd() * 200) * force);
		return false;
	});
	for (let i = 0; i < 5 * force; i++) splash(rain, box.x + rnd() * box.w, box.y, 2, 220 * force, rnd);
	for (const d of rain.glass) {
		const dist = Math.hypot(d.x - cx, d.y - cy);
		if (dist > reach * 1.6 || !dist) continue;
		const push = (1 - dist / (reach * 1.6)) * 9 * force;
		d.x += ((d.x - cx) / dist) * push;
		d.y += ((d.y - cy) / dist) * push;
		// The heavier ones let go and run.
		if (d.r > RUNS * 0.7 && rnd() < 0.5) d.r = Math.max(d.r, RUNS * 1.25);
	}
	ripple(rain, cx, cy);
}

export interface Weather {
	w: number;
	h: number;
	/** How hard it rains, 0..1. */
	pour: number;
	/** Drop size, 1 as designed. */
	size: number;
	/** Sideways pull on the rain in the air, pixels a second. */
	wind?: number;
}

export function step(rain: Rain, dt: number, { w, h, pour, size, wind = 0 }: Weather, rnd: Random = Math.random): void {
	const area = (w * h) / 1_000_000;
	rain.due[0] += dt * area * (3 + pour * 75);
	rain.due[1] += dt * (w / 1000) * (3 + pour * 110);
	for (; rain.due[0] >= 1; rain.due[0]--)
		if (rain.glass.length < LIMITS.glass)
			rain.glass.push({ x: rnd() * w, y: rnd() * h, r: (3.5 + rnd() ** 3 * 9) * size, vy: 0 });
		else {
			// A full pane: the new drop lands on one already there and feeds it.
			const d = rain.glass[Math.floor(rnd() * rain.glass.length)];
			d.r = Math.min(16 * size, Math.hypot(d.r, 3 * size));
		}
	for (; rain.due[1] >= 1; rain.due[1]--)
		if (rain.falling.length < LIMITS.falling)
			rain.falling.push({ x: rnd() * w, y: -20 - rnd() * 60, r: (1.2 + rnd() * 1.6) * size, vy: 700 + rnd() * 500 });

	// Glass: heavy drops run, taking what they touch.
	for (const d of rain.glass) {
		if (d.r < RUNS * size) continue;
		d.vy = Math.min(420, d.vy + (d.r - RUNS * size + 2) * 26 * dt);
		d.y += d.vy * dt;
		d.x += (rnd() - 0.5) * d.vy * dt * 0.5;
		d.r -= d.vy * dt * 0.006; // left behind as its trail
		if (d.r < RUNS * size) d.vy = 0;
	}
	for (const d of rain.glass) {
		if (!d.vy || d.r <= 0) continue;
		for (const o of rain.glass) {
			if (o === d || o.r <= 0 || Math.abs(o.x - d.x) > d.r + o.r) continue;
			if (Math.hypot(o.x - d.x, o.y - d.y) < (d.r + o.r) * 0.8) {
				d.r = Math.min(18 * size, Math.hypot(d.r, o.r * 0.8));
				o.r = 0;
			}
		}
	}
	rain.glass = rain.glass.filter((d) => d.r > 0 && d.y - d.r < h);

	// The air: a drop crossing the top of a solid breaks on it.
	rain.falling = rain.falling.filter((d) => {
		const from = d.y;
		d.vy += 900 * dt;
		d.y += d.vy * dt;
		d.x += wind * dt;
		for (const s of rain.solids.values()) {
			if (d.x < s.x || d.x > s.x + s.w) continue;
			const top = topAt(s, d.x);
			if (from > top || d.y < top) continue;
			// Some pass in front of it, or nothing would reach the lines below.
			if (rnd() < 0.35) continue;
			splash(rain, d.x, top, 2 + Math.round(d.r), 120, rnd);
			if (rain.beads.length < LIMITS.beads) rain.beads.push({ key: s.key, at: d.x - s.x, r: d.r * 1.3, under: false });
			return false;
		}
		if (d.y < h) return true;
		ripple(rain, d.x, h - 2 - rnd() * 14);
		return false;
	});

	// On the solids: beads creep to the nearer end, pool, spill over, hang underneath and let go.
	const kept: Bead[] = [];
	for (const b of rain.beads) {
		const s = rain.solids.get(b.key);
		if (!s || b.r <= 0) continue;
		const near = kept.find((o) => o.key === b.key && o.under === b.under && Math.abs(o.at - b.at) < o.r + b.r);
		if (near) {
			near.r = Math.min(7 * size, Math.hypot(near.r, b.r * 0.8));
			continue;
		}
		if (b.under) {
			b.r += dt * pour * 0.5;
			const low = bottomAt(s, s.x + b.at);
			if (!Number.isFinite(low)) continue;
			if (b.r > (s.ink ? 3.2 : 4.5) * size && rnd() < dt * 2) {
				rain.falling.push({ x: s.x + b.at, y: low + b.r, r: b.r * 0.7, vy: 40 });
				continue;
			}
		} else if (s.ink) {
			// On letters it rolls downhill, gathers in the hollows, and seeps under once heavy.
			const x = s.x + b.at;
			const slope = topAt(s, x + 3) - topAt(s, x - 3);
			if (!Number.isFinite(topAt(s, x))) {
				throwOff(rain, x, s.y + s.h * 0.5, b.r * 0.8, 20);
				continue;
			}
			// A neighbouring gap (NaN or infinite slope) is an edge it can roll off.
			if (Math.abs(slope) > 0.5) b.at += (slope > 0 ? 1 : -1) * Math.min(26, b.r * b.r * 3) * dt;
			if (b.r > 3.6 * size || b.at < 0 || b.at > s.w) {
				b.under = true;
				b.at = Math.min(s.w - 1, Math.max(0, b.at));
			}
		} else if (b.r > 2.6 * size || topAt(s, s.x + b.at) > s.y + 1) {
			// On a curve it runs off faster.
			const slope = 1 + (topAt(s, s.x + b.at) - s.y) * 0.6;
			b.at += (b.at < s.w / 2 ? -1 : 1) * b.r * b.r * 2.4 * slope * dt;
			if (b.at < 0 || b.at > s.w) {
				b.under = true;
				b.at = Math.min(s.w - 2, Math.max(2, b.at));
			}
		} else b.r -= dt * 0.12; // a speck dries
		kept.push(b);
	}
	rain.beads = kept.filter((b) => b.r > 0.6);

	rain.splashes = rain.splashes.filter((p) => {
		p.vy += 700 * dt;
		p.x += p.vx * dt;
		p.y += p.vy * dt;
		return (p.life -= dt) > 0;
	});
	rain.ripples = rain.ripples.filter((r) => (r.age += dt) < 0.6);
}

/** Three box passes over an RGBA square, near enough a gaussian. Run once a cover: the fogged glass
 *  needs no live filter. */
export function boxBlur(data: Uint8ClampedArray, side: number, radius: number): void {
	const from = new Uint8ClampedArray(data.length);
	const span = radius * 2 + 1;
	for (let pass = 0; pass < 6; pass++) {
		from.set(data);
		const along = pass % 2 ? side * 4 : 4;
		const across = pass % 2 ? 4 : side * 4;
		for (let line = 0; line < side; line++) {
			const base = line * across;
			const at = (i: number) => base + Math.min(side - 1, Math.max(0, i)) * along;
			for (let c = 0; c < 3; c++) {
				let sum = 0;
				for (let i = -radius; i <= radius; i++) sum += from[at(i) + c];
				for (let i = 0; i < side; i++) {
					data[at(i) + c] = sum / span;
					sum += from[at(i + radius + 1) + c] - from[at(i - radius) + c];
				}
			}
		}
	}
}
