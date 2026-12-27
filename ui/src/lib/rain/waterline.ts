// A line of water: the 1D wave equation on evenly spaced points. A push makes two waves that run
// apart at the wave speed, bounce off the ends and die away. The seek bar and the puddle at the
// foot of the rain are both one of these. Units are CSS pixels and seconds.

export interface Water {
	/** Height of each point above rest, up positive. */
	u: Float32Array;
	v: Float32Array;
	gap: number;
	/** How fast a wave travels. */
	c: number;
	/** How fast it dies, per second. */
	damping: number;
	/** Points at each end that soak waves up, like a beach. 0 gives hard walls. */
	beach: number;
	/** How fast neighbours drag each other to one speed: short jagged ripples die first, long ones
	 *  barely notice. 0 is water with no drag at all. */
	viscosity: number;
}

export function newWater(
	length: number,
	{ gap = 3, c = 80, damping = 0.8, beach = 0, viscosity = 0 } = {}
): Water {
	const n = Math.max(3, Math.ceil(length / gap) + 1);
	return { u: new Float32Array(n), v: new Float32Array(n), gap, c, damping, beach, viscosity };
}

/** Something touches the surface at `x`: `push` is the speed it gives the water, down negative. */
export function poke(w: Water, x: number, push: number): void {
	const at = Math.round(x / w.gap);
	for (let i = -2; i <= 2; i++) {
		const n = at + i;
		if (n >= 0 && n < w.v.length) w.v[n] += push * (1 - Math.abs(i) / 3);
	}
}

/** `hold` is a float bobbing at `x`: that point is at `height` whatever the water around does. */
export function stepWater(w: Water, dt: number, hold?: { x: number; height: number }): void {
	const { u, v, gap, c, damping, beach, viscosity } = w;
	const n = u.length;
	// Stable only while a wave crosses less than one gap a step, and the drag less than evens it out.
	const steps = Math.max(1, Math.ceil((dt * c * 2) / gap), Math.ceil(dt * viscosity * 4));
	const h = dt / steps;
	const k = (c * c) / (gap * gap);
	const keep = Math.exp(-damping * h);
	const held = hold ? Math.min(n - 1, Math.max(0, Math.round(hold.x / gap))) : -1;
	for (let s = 0; s < steps; s++) {
		let before = v[0];
		for (let i = 0; i < n; i++) {
			const mine = v[i];
			const drag = (before - 2 * mine + v[i < n - 1 ? i + 1 : n - 1]) * viscosity;
			before = mine;
			const left = u[i > 0 ? i - 1 : 0];
			const right = u[i < n - 1 ? i + 1 : n - 1];
			// The neighbours pull it along, and gravity pulls it back to level.
			v[i] = (mine + ((left - 2 * u[i] + right) * k - u[i] * 6 + drag) * h) * keep;
			const edge = Math.min(i, n - 1 - i);
			if (edge < beach) v[i] *= 1 - (1 - edge / beach) * Math.min(1, h * 14);
		}
		for (let i = 0; i < n; i++) u[i] += v[i] * h;
		if (held >= 0) {
			u[held] = hold!.height;
			v[held] = 0;
		}
	}
}

export function heightAt(w: Water, x: number): number {
	const at = Math.min(w.u.length - 1, Math.max(0, x / w.gap));
	const i = Math.floor(at);
	const next = Math.min(w.u.length - 1, i + 1);
	return w.u[i] + (w.u[next] - w.u[i]) * (at - i);
}

/** Flat enough that there is nothing left to draw moving. */
export function still(w: Water): boolean {
	for (let i = 0; i < w.u.length; i++)
		if (Math.abs(w.u[i]) > 0.06 || Math.abs(w.v[i]) > 1.5) return false;
	return true;
}
