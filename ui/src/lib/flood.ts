// The physics of the water filling the window, beyond the pushes of the 1D wave equation
// (waterline.ts): a standing swell, things floating in it, and air rising through it. Units are CSS
// pixels and seconds, a metre being 110 px as in rain.ts.

export const G = 9.81 * 110;

/** Angular frequency of a water wave of wavenumber `k` in water `depth` deep (linear wave theory). */
export const omega = (k: number, depth: number) => Math.sqrt(G * k * Math.tanh(k * Math.max(0, depth)));

/** Trains of different length and heading, a long swell under short chop: wavelength, height,
 *  direction, phase. */
const TRAINS = [
	[640, 6, 1, 0],
	[263, 3.1, -1, 1.7],
	[131, 1.5, 1, 4.1],
	[71, 0.7, -1, 2.6]
] as const;

/** Where each train stands in its cycle. Stepped frame by frame, never worked out from the clock: a
 *  wave's speed changes with the depth, so `speed x elapsed time` would leap as the water rose, by
 *  more the longer the app had been up. */
export type Swell = number[];
export const newSwell = (): Swell => TRAINS.map(([, , , phase]) => phase);
export function stepSwell(swell: Swell, dt: number, depth: number): void {
	TRAINS.forEach(([length, , way], i) => {
		swell[i] = (swell[i] - way * omega((2 * Math.PI) / length, depth) * dt) % (2 * Math.PI);
	});
}

/** How far the surface stands above rest at `x`. A film of water carries no swell, and a calm night
 *  (`storm` 0) less than a downpour. */
export function swellAt(x: number, swell: Swell, depth: number, storm: number): number {
	const size = Math.min(1, depth / 90) * (0.55 + 0.45 * storm);
	if (size <= 0) return 0;
	let y = 0;
	for (let i = 0; i < TRAINS.length; i++) {
		const [length, height] = TRAINS[i];
		const at = ((2 * Math.PI) / length) * x + swell[i];
		// Peaked crests and flat troughs, as a trochoidal wave has them.
		y += height * (Math.sin(at) - 0.22 * Math.cos(2 * at));
	}
	return y * size;
}

export interface Float {
	y: number;
	v: number;
}
const STIFF = 26;
const DRAG = 4.6;
/** Buoyancy as a damped spring about where the water would hold the thing. */
export function bob(s: Float, target: number, dt: number): void {
	const steps = Math.max(1, Math.ceil(dt * 120));
	const h = dt / steps;
	for (let i = 0; i < steps; i++) {
		s.v += ((target - s.y) * STIFF - s.v * DRAG) * h;
		s.y += s.v * h;
	}
}

/** How deep a thing must lie to ride the water fully. Long, so that neighbours at nearly one depth
 *  are moved nearly alike. */
const REACH = 160;

/** Where the water wants a floating thing at `x` whose lower edge is `bottom`, with the surface at
 *  `water` there and at `still` when flat. A field varying slowly over the view, not a rhythm of
 *  each thing's own: what sits together, a cover and its caption, then moves together. */
export function ride(x: number, bottom: number, water: number, still: number, t: number) {
	const sunk = Math.min(1, Math.max(0, (bottom - water) / REACH));
	const roll = t * 1.3 - x * 0.012;
	return {
		sunk,
		lift: sunk * ((water - still) * 1.2 - 3 + Math.sin(roll) * 4.5),
		drift: sunk * Math.sin(t * 0.8 - x * 0.007) * 3,
		/** Degrees of lean, before the slope of the surface is added. */
		sway: sunk * Math.sin(roll * 0.7) * 1.3
	};
}

export interface Bubble {
	x: number;
	y: number;
	r: number;
	phase: number;
}
/** Bigger bubbles rise faster and all of them zigzag; one that reaches `surface` is gone. */
export function stepBubbles(bubbles: Bubble[], dt: number, surface: (x: number) => number): Bubble[] {
	return bubbles.filter((b) => {
		b.phase += dt * 7;
		b.x += Math.sin(b.phase) * b.r * 3 * dt;
		b.y -= (34 + b.r * 16) * dt;
		return b.y - b.r > surface(b.x);
	});
}
