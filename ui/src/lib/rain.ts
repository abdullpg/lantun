// Rain on a window, as numbers: drops on the glass, rain falling in front of it, and the water that
// lands on whatever is solid there (covers, buttons, lines of lyrics). Units are CSS pixels, so the
// render resolution changes nothing here. RainGlass.svelte draws it.
import { newWater, poke, stepWater, type Water } from './waterline.ts';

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
	/** A surface that moves (the seek line's wave): how far it stands above where it lies flat, at
	 *  `x` from the left, now. */
	lift?: (x: number) => number;
}
const column = (s: Solid, x: number) => Math.min(s.ink!.top.length - 1, Math.max(0, Math.floor(x - s.x)));
/** Where water hangs under a solid at `x`. */
export function bottomAt(s: Solid, x: number): number {
	if (s.lift) return s.y + s.h - s.lift(x - s.x);
	if (!s.ink) return s.y + s.h;
	const v = s.ink.bottom[column(s, x)];
	return v < 0 ? Infinity : s.y + v;
}
/** A ring where a drop or a word struck water. */
export interface Ripple {
	x: number;
	y: number;
	age: number;
	/** On the water along the floor: it rides the surface as that moves. */
	pool?: boolean;
}
export interface Drop {
	x: number;
	y: number;
	r: number;
	vy: number;
	/** Sideways speed, for rain in the air; the wind's until something else gives it one. */
	vx?: number;
}
/** Water standing on a solid: `at` pixels from its left, `r` the radius of a dome of its volume. */
export interface Bead {
	key: unknown;
	at: number;
	r: number;
	/** Hanging beneath a letter. */
	under: boolean;
	/** Speed along the surface, right positive. */
	v?: number;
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
	/** What fell on something solid in the last step. */
	hits: { key: unknown; x: number; r: number }[];
	/** The water along the floor: how deep, whether the plug is out, and its moving surface. */
	depth: number;
	draining: boolean;
	pool: Water;
	/** How fast each solid is moving, and when that was measured; `clock` is the time it reads. */
	motion: Map<unknown, { vy: number; t: number }>;
	clock: number;
}
export const newRain = (): Rain => ({
	glass: [],
	falling: [],
	beads: [],
	splashes: [],
	ripples: [],
	solids: new Map(),
	due: [0, 0],
	hits: [],
	depth: 0,
	draining: false,
	motion: new Map(),
	clock: 0,
	pool: newWater(8, { gap: 5, c: 140, damping: 1.1 })
});

export const LIMITS = { glass: 520, falling: 240, beads: 320, splashes: 600, ripples: 70, depth: 11 };
/** A metre is 110 px (see `terminal`), and everything falls by the same pull. */
const GRAVITY = 9.81 * 110;
/** Water collected from the fine rain and lost to the air, radius a second. */
const CATCH = 0.35;
const DRY = 0.07;
/** A hanging drop this big weighs more than its neck holds (Tate): it falls, leaving a quarter. */
const DRIPS = 4.2;
/** A standing puddle this big on level ground spreads until it finds the edge. */
const CREEPS = 7;
/** How fast a drop of radius `r` falls once the air holds it back as hard as gravity pulls: Atlas
 *  et al. (1973), 9.65 - 10.3 e^(-0.6 D) m/s for a diameter of D mm, a pixel of radius taken as
 *  1.2 mm of diameter and a metre a second as 110 px. */
export const terminal = (r: number) => Math.max(220, 110 * (9.65 - 10.3 * Math.exp(-0.72 * r)));
/** Past this height water cannot stand (surface tension against its own weight): it spreads. */
export const PUDDLE = 4.2;
/** Half the width of standing water holding as much as a dome of radius `r`. */
export const halfWidth = (r: number) => (r <= PUDDLE ? r : Math.sqrt((r * r * r) / PUDDLE));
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
	if (s.lift) return s.y - s.lift(x - s.x);
	if (s.ink) {
		const v = s.ink.top[column(s, x)];
		return v < 0 ? Infinity : s.y + v;
	}
	const r = Math.min(s.round ?? 0, s.w / 2, s.h / 2);
	const into = Math.max(0, r - Math.min(x - s.x, s.x + s.w - x));
	return s.y + r - Math.sqrt(Math.max(0, r * r - into * into));
}

function ripple(rain: Rain, x: number, y: number, pool?: boolean) {
	if (rain.ripples.length < LIMITS.ripples) rain.ripples.push({ x, y, age: 0, pool });
}

/** Water thrown off: it flies as a real drop, so it can land on what is below. */
function throwOff(rain: Rain, x: number, y: number, r: number, vy: number, vx?: number) {
	if (rain.falling.length < LIMITS.falling + LIMITS.beads) rain.falling.push({ x, y, r, vy, vx });
}

/** The solids as they are now, `dt` seconds after the last call. Water has inertia: a surface that
 *  falls away faster than it can follow (a fast scroll) leaves it in the air, one that stops after
 *  rising lets it fly on, a popping word tosses it, and one that leaves drops it. A solid handed
 *  over again as the same object has not been looked at since, so it has not moved. */
export function setSolids(rain: Rain, solids: Solid[], dt = 0.033, rnd: Random = Math.random): void {
	rain.clock += dt;
	const next = new Map(solids.map((s) => [s.key, s]));
	// The speed before and after, for what was measured again this time.
	const moved = new Map<unknown, { was: number; is: number }>();
	const motion: Rain['motion'] = new Map();
	for (const [key, is] of next) {
		const was = rain.solids.get(key);
		const last = rain.motion.get(key);
		if (!was || was === is) {
			motion.set(key, last ?? { vy: 0, t: rain.clock });
			continue;
		}
		const vy = (is.y - was.y) / Math.max(dt, rain.clock - (last?.t ?? rain.clock - dt));
		moved.set(key, { was: last && rain.clock - last.t < 0.2 ? last.vy : 0, is: vy });
		motion.set(key, { vy, t: rain.clock });
	}
	rain.beads = rain.beads.filter((b) => {
		const was = rain.solids.get(b.key);
		if (!was) return false;
		const is = next.get(b.key);
		const x = was.x + b.at;
		const y = b.under ? bottomAt(was, x) : topAt(was, x);
		if (!Number.isFinite(y)) return false;
		if (!is) {
			throwOff(rain, x, y, b.r * 0.8, Math.max(-600, Math.min(600, rain.motion.get(b.key)?.vy ?? 20)));
			return false;
		}
		// The letters under it changed (a clock ticking over): nothing holds it now.
		if (!Number.isFinite(b.under ? bottomAt(is, is.x + b.at) : topAt(is, is.x + b.at))) {
			throwOff(rain, x, y, b.r * 0.9, 20);
			return false;
		}
		const v = moved.get(b.key);
		if (v && !b.under) {
			const dropped = v.is > 0 && v.is - v.was > 200;
			const stopped = v.was < -200 && v.is - v.was > 200;
			if (dropped || stopped) {
				throwOff(rain, x, y - 1, b.r * 0.85, stopped ? v.was * 0.7 : Math.max(0, v.was));
				return false;
			}
		}
		const rose = was.y - is.y;
		if (Math.abs(was.x - is.x) < 40 && (rose < 1.5 || rnd() > rose / 10)) return true;
		splash(rain, x, y, 2, 120, rnd);
		throwOff(rain, x, y - 2, b.r * 0.8, -Math.min(420, (Math.max(0, rose) / dt) * 0.5));
		return false;
	});
	rain.solids = next;
	rain.motion = motion;
}

/** The view lurched by `dy` pixels (a scroll): the water on the floor sloshes and heavy drops on the
 *  glass are shaken loose. */
export function jolt(rain: Rain, dy: number, rnd: Random = Math.random): void {
	const hard = Math.min(1, Math.abs(dy) / 120);
	for (let i = 0; i < 4; i++) poke(rain.pool, rnd() * rain.pool.u.length * rain.pool.gap, (rnd() - 0.5) * 60 * hard);
	for (const d of rain.glass) if (d.r > RUNS * 0.7 && rnd() < hard * 0.25) d.r = Math.max(d.r, RUNS * 1.15);
}

/** Pulls the plug: the water on the floor runs out, then gathers again. */
export function drain(rain: Rain): void {
	if (rain.depth > 1) rain.draining = true;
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
	/** How deep the water on the floor may get, pixels: a puddle, or the window filling up. */
	fill?: number;
	/** Where the water on the floor lies at `x`, waves and swell and all, as it is drawn. */
	surface?: (x: number) => number;
}

/** Lets a bead go from the end of what it was on, moving as it was. */
function letGo(rain: Rain, s: Solid, b: Bead, vx: number, vy: number) {
	const side = b.at < s.w / 2 ? -1 : 1;
	const edge = Math.min(s.x + s.w - 0.5, Math.max(s.x + 0.5, s.x + b.at));
	const top = topAt(s, edge);
	const y = Number.isFinite(top) ? top : s.y + s.h * 0.5;
	// Just past the side, so it doesn't strike the thing it is leaving.
	throwOff(rain, side < 0 ? s.x - 0.5 - b.r * 0.3 : s.x + s.w + 0.5 + b.r * 0.3, y, b.r * 0.9, Math.max(10, vy), vx);
}

/** A bead on a smooth top. It stays exactly where it is until gravity along the slope beats the
 *  grip of its contact line (Furmidge: a small drop holds on steeper ground than a heavy one), and
 *  lets go where the side turns steep. A puddle reaching past the end sheds a drop over it. False
 *  once it has left. */
function slide(rain: Rain, s: Solid, b: Bead, dt: number, size: number): boolean {
	const x = s.x + Math.min(s.w, Math.max(0, b.at));
	const left = Math.max(s.x, x - 1.5);
	const right = Math.min(s.x + s.w, x + 1.5);
	const slope = right > left ? (topAt(s, right) - topAt(s, left)) / (right - left) : 0;
	const cos = 1 / Math.hypot(1, slope);
	const sin = slope * cos;
	const pull = GRAVITY * sin;
	if (!s.lift && Math.abs(sin) < 0.2 && b.r > CREEPS * size) b.at += (b.at < s.w / 2 ? -1 : 1) * (4 + (b.r - CREEPS * size) * 12) * dt;
	const wide = halfWidth(b.r);
	const over = b.at < wide ? -1 : b.at > s.w - wide ? 1 : 0;
	// Standing water only: one already sliding takes all of itself with it.
	if (over && Math.abs(sin) < 0.2 && b.r ** 3 - PUDDLE ** 3 > 12) {
		const shed = Math.min(3.5, Math.cbrt(b.r ** 3 - PUDDLE ** 3));
		b.r = Math.cbrt(b.r ** 3 - shed ** 3);
		const edge = over < 0 ? s.x + 0.5 : s.x + s.w - 0.5;
		throwOff(rain, edge + over * (0.5 + shed * 0.3), topAt(s, edge), shed, 20, over * 12);
	}
	const hold = (GRAVITY * 0.3) / (b.r * b.r);
	let v = b.v ?? 0;
	if (Math.abs(v) < 1 && Math.abs(pull) <= hold) v = 0;
	else v += (pull - Math.sign(v || pull) * hold * 0.5 - v * 3) * dt;
	b.v = v;
	b.at += v * cos * dt;
	const downhill = v * sin > 0;
	if (b.at >= 0 && b.at <= s.w && !(downhill && Math.abs(sin) > 0.93)) return true;
	letGo(rain, s, b, v * cos, v * sin);
	return false;
}

/** The biggest drop a thing can carry. */
const most = (s: Solid, size: number) => (s.ink ? (s.h < 26 ? 3.4 : 7) : 12) * size;

export function step(rain: Rain, dt: number, { w, h, pour, size, wind = 0, fill = LIMITS.depth, surface }: Weather, rnd: Random = Math.random): void {
	const level = (x: number) => surface?.(x) ?? h - rain.depth;
	rain.hits.length = 0;
	const columns = Math.ceil(w / rain.pool.gap) + 1;
	if (rain.pool.u.length !== Math.max(3, columns)) rain.pool = newWater(w, { gap: 5, c: 140, damping: 2.2 });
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
		if (rain.falling.length < LIMITS.falling) {
			// It has already fallen a long way: at its terminal speed.
			const r = (1.2 + rnd() * 1.6) * size;
			rain.falling.push({ x: rnd() * w, y: -20 - rnd() * 60, r, vy: terminal(r) * (0.94 + rnd() * 0.12) });
		}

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
	rain.glass = rain.glass.filter((d) => d.r > 0 && d.y - d.r < h - (rain.depth > LIMITS.depth ? rain.depth : 0));

	// The air: gravity against drag, the wind carrying it; a drop crossing the top of a solid breaks
	// on it.
	rain.falling = rain.falling.filter((d) => {
		const from = d.y;
		const vt = terminal(d.r);
		d.vy += GRAVITY * (1 - (d.vy * Math.abs(d.vy)) / (vt * vt)) * dt;
		const vx = d.vx ?? wind;
		d.vx = vx + (wind - vx) * Math.min(1, (GRAVITY / vt) * dt);
		d.y += d.vy * dt;
		d.x += d.vx * dt;
		for (const s of rain.solids.values()) {
			if (d.x < s.x || d.x > s.x + s.w) continue;
			const top = topAt(s, d.x);
			// Drowned things are no longer in the rain.
			if (from > top || d.y < top || (rain.depth > LIMITS.depth && top > level(d.x))) continue;
			// Some pass in front of it, or nothing would reach the lines below.
			if (rnd() < 0.35) continue;
			splash(rain, d.x, top, 2 + Math.round(d.r), Math.min(200, Math.abs(d.vy) * 0.18), rnd);
			// What the splash doesn't carry off stays.
			if (rain.beads.length < LIMITS.beads)
				rain.beads.push({ key: s.key, at: d.x - s.x, r: d.r < 3 ? d.r * 1.3 : d.r * 0.85, under: false });
			rain.hits.push({ key: s.key, x: d.x, r: d.r });
			return false;
		}
		const water = level(d.x);
		if (d.y < water) return true;
		if (!rain.draining) rain.depth = Math.min(Math.max(fill, rain.depth), rain.depth + (d.r * d.r * 14) / w);
		poke(rain.pool, d.x, -Math.min(22, d.r * Math.abs(d.vy) * 0.008));
		splash(rain, d.x, water, 1 + Math.round(d.r / 2), Math.min(160, Math.abs(d.vy) * 0.12), rnd);
		ripple(rain, d.x, water, true);
		return false;
	});
	// Asked to fill the window, it rises as fast as it rains: about half a minute in a downpour.
	if (!rain.draining && fill > LIMITS.depth && rain.depth < fill)
		rain.depth = Math.min(fill, rain.depth + (dt * Math.min(1, pour + 0.2) * fill) / 30);
	// Out through the floor: with the plug pulled, or above the level asked for, as fast as
	// Torricelli lets it (speed goes with the root of the depth). A puddle also dries.
	if (rain.draining || rain.depth > fill) {
		rain.depth = Math.max(0, rain.depth - 7 * Math.sqrt(rain.depth) * dt);
		if (rain.depth <= (rain.draining ? 0.5 : fill)) rain.draining = false;
	} else if (fill <= LIMITS.depth) rain.depth -= rain.depth * Math.min(1, dt * 0.06);
	// Waves run faster in deeper water (the root of g times the depth), up to a point.
	rain.pool.c = Math.min(230, Math.max(110, Math.sqrt(GRAVITY * rain.depth) * 0.45));
	stepWater(rain.pool, dt);

	// On the solids: beads hold, merge, slide off edges as they grow, or hang under a letter and drip.
	const kept: Bead[] = [];
	for (const b of rain.beads) {
		const s = rain.solids.get(b.key);
		if (!s || b.r <= 0) continue;
		const near = kept.find((o) => o.key === b.key && o.under === b.under && Math.abs(o.at - b.at) < (halfWidth(o.r) + halfWidth(b.r)) * 1.7);
		if (near) {
			// Nothing is lost when two meet: their volumes add, and the middle moves to the heavier.
			const [a, c] = [near.r ** 3, b.r ** 3];
			near.at = (near.at * a + b.at * c) / (a + c);
			near.r = Math.min(most(s, size), Math.cbrt(a + c));
			continue;
		}
		// Gone under: it is part of the water now.
		if (topAt(s, s.x + b.at) > level(s.x + b.at) && rain.depth > LIMITS.depth) continue;
		// It grows with what it catches and shrinks as it dries: in any real rain the small ones swell
		// until they touch, run together, and one of them is too heavy to stay.
		b.r = Math.min(Math.max(b.r, most(s, size)), b.r + (CATCH * pour - DRY) * dt);
		// Nothing as thin as a line holds a big drop on top: it wraps round and hangs.
		if (!s.ink && s.h <= 14 && !b.under && b.r > 3.4 * size) b.under = true;
		if (b.under) {
			b.r += dt * pour * 0.5;
			// Under a moving line it runs to the lowest point.
			if (s.lift) {
				const x = s.x + b.at;
				const slope = (bottomAt(s, x + 3) - bottomAt(s, x - 3)) / 6;
				b.at = Math.min(s.w - 0.5, Math.max(0.5, b.at + Math.max(-60, Math.min(60, slope * 90)) * dt));
			}
			const low = bottomAt(s, s.x + b.at);
			if (!Number.isFinite(low)) {
				throwOff(rain, s.x + b.at, s.y + s.h * 0.5, b.r * 0.9, 20);
				continue;
			}
			if (b.r >= DRIPS * size) {
				const fell = b.r * Math.cbrt(0.75);
				throwOff(rain, s.x + b.at, low + b.r, fell, 40, 0);
				b.r *= Math.cbrt(0.25);
			}
		} else if (s.ink) {
			// On letters it rolls downhill, gathers in the hollows, and seeps under once heavy.
			const x = s.x + b.at;
			const slope = topAt(s, x + 3) - topAt(s, x - 3);
			if (!Number.isFinite(topAt(s, x))) {
				throwOff(rain, x, s.y + s.h * 0.5, b.r * 0.9, 20);
				continue;
			}
			// A neighbouring gap (NaN or infinite slope) is an edge it can roll off.
			if (Math.abs(slope) > 0.5) b.at += (slope > 0 ? 1 : -1) * Math.min(26, b.r * b.r * 3) * dt;
			if (b.at < 0 || b.at > s.w - 0.5) {
				const dir = b.at < 0 ? -1 : 1;
				letGo(rain, s, b, dir * 20, 20);
				continue;
			}
			if (b.r > 3.6 * size) {
				if (!Number.isFinite(bottomAt(s, s.x + b.at))) {
					throwOff(rain, s.x + b.at, s.y + s.h * 0.5, b.r * 0.9, 20);
					continue;
				}
				b.under = true;
			}
		} else if (!slide(rain, s, b, dt, size)) continue;
		kept.push(b);
	}
	rain.beads = kept.filter((b) => b.r > 0.6);

	rain.splashes = rain.splashes.filter((p) => {
		p.vy += GRAVITY * dt;
		p.x += p.vx * dt;
		p.y += p.vy * dt;
		// Spray falling back into the water is gone into it.
		return (p.life -= dt) > 0 && !(p.vy > 0 && rain.depth > 0.6 && p.y > level(p.x));
	});
	rain.ripples = rain.ripples.filter((r) => (r.age += dt) < 0.6);
}

/** The pointer passing through at `(x, y)` with speed `(vx, vy)`: it pushes the rain in the air
 *  aside, flicks water off what it sweeps over, drags drops on the glass and stirs the puddle. */
export function disturb(
	rain: Rain,
	{ x, y, vx, vy }: { x: number; y: number; vx: number; vy: number },
	floor: number,
	rnd: Random = Math.random
): void {
	const speed = Math.hypot(vx, vy);
	for (const d of rain.falling) {
		const dx = d.x - x;
		const dy = d.y - y;
		const dist = Math.hypot(dx, dy);
		if (dist > 70 || !dist) continue;
		const k = 1 - dist / 70;
		d.vx = (d.vx ?? 0) + ((dx / dist) * 140 + vx * 0.3) * k;
		d.vy += ((dy / dist) * 140 + vy * 0.3) * k;
	}
	if (speed < 80) return; // resting or creeping: it touches nothing hard enough
	rain.beads = rain.beads.filter((b) => {
		const s = rain.solids.get(b.key);
		if (!s) return false;
		const at = s.x + b.at;
		const top = b.under ? bottomAt(s, at) : topAt(s, at);
		if (!Number.isFinite(top) || Math.hypot(at - x, top - y) > 16 + b.r) return true;
		throwOff(rain, at, top - 2, b.r * 0.85, Math.min(200, vy * 0.35) - 40 - rnd() * 60, vx * 0.35);
		return false;
	});
	for (const d of rain.glass) {
		if (Math.hypot(d.x - x, d.y - y) > d.r + 14) continue;
		d.x += Math.max(-8, Math.min(8, vx * 0.012));
		d.y += Math.max(-8, Math.min(8, vy * 0.012));
		if (d.r > RUNS * 0.6) d.r = Math.max(d.r, RUNS * 1.2);
	}
	if (y > floor - rain.depth - 26) poke(rain.pool, x, -Math.min(60, speed * 0.05));
}

/** Three box passes over an RGBA picture `w` wide, near enough a gaussian. Run once a picture: the
 *  fogged glass needs no live filter. */
export function boxBlur(data: Uint8ClampedArray, w: number, radius: number, h = w): void {
	const from = new Uint8ClampedArray(data.length);
	const span = radius * 2 + 1;
	for (let pass = 0; pass < 6; pass++) {
		from.set(data);
		const down = pass % 2 === 1;
		const [lines, length] = down ? [w, h] : [h, w];
		const along = down ? w * 4 : 4;
		const across = down ? 4 : w * 4;
		for (let line = 0; line < lines; line++) {
			const base = line * across;
			const at = (i: number) => base + Math.min(length - 1, Math.max(0, i)) * along;
			for (let c = 0; c < 3; c++) {
				let sum = 0;
				for (let i = -radius; i <= radius; i++) sum += from[at(i) + c];
				for (let i = 0; i < length; i++) {
					data[at(i) + c] = sum / span;
					sum += from[at(i + radius + 1) + c] - from[at(i - radius) + c];
				}
			}
		}
	}
}
