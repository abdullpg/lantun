// What goes with the rain besides water: its sound, lightning, the hour's colour, and how much
// picture the machine can keep up with. Pure functions; RainGlass.svelte acts on them.

/** How loud the rain is, 0..1. It steps back while someone is singing. */
export function rainGain(volume: number, pour: number, singing: boolean, playing: boolean): number {
	if (!playing || volume <= 0) return 0;
	return (volume / 100) * (0.5 + Math.min(1, pour) * 0.5) * (singing ? 0.35 : 1);
}

export interface Storm {
	/** The loudness the song has been sitting at. */
	calm: number;
	/** Seconds since the last strike. */
	since: number;
}
export const newStorm = (): Storm => ({ calm: 0.3, since: 8 });

/** True when the song bursts out of a quieter stretch, or now and then on its own in a heavy
 *  downpour (`pour` above 0.45); never twice within 14 seconds. */
export function strikes(storm: Storm, loud: number, dt: number, pour = 0, rnd: () => number = Math.random): boolean {
	storm.since += dt;
	const jump = loud - storm.calm;
	storm.calm += (loud - storm.calm) * Math.min(1, dt / 5);
	if (storm.since < 14) return false;
	const burst = jump >= 0.28 && loud >= 0.55;
	const weather = storm.since > 20 && rnd() < (dt * Math.max(0, pour - 0.45)) / 10;
	if (!burst && !weather) return false;
	storm.since = 0;
	return true;
}

/** The bow at an hour of the day while the rain is light (`pour` under 0.4): how high the sun is in
 *  degrees, where the point opposite it falls across the view, and how strong. A sun above 42 degrees
 *  puts the whole bow under the horizon, so there is none through the middle of the day. */
export function rainbow(hour: number, pour: number): { sun: number; x: number; strength: number } | null {
	const sun = 70 * Math.sin((Math.PI * (hour - 6)) / 12);
	const strength = Math.min(1, (0.4 - pour) / 0.2);
	if (hour <= 6 || hour >= 18 || sun >= 40 || strength <= 0) return null;
	// The morning sun is in the east, so its bow stands in the west; the evening's the other way.
	return { sun, x: hour < 12 ? 0.3 : 0.7, strength: strength * Math.min(1, sun / 6, (40 - sun) / 6) };
}

export type Stroke = { width: number; points: [number, number][] };

/** A lightning channel from the top of the sky at `x`, down `height`: the path is halved and nudged
 *  again and again, which is what makes it jagged at every size, and thinner forks leave it. */
export function bolt(x: number, height: number, rnd: () => number = Math.random): Stroke[] {
	const jag = (from: [number, number], to: [number, number], sway: number): [number, number][] => {
		let line = [from, to];
		for (; sway > 3; sway /= 2) {
			const finer: [number, number][] = [line[0]];
			for (let i = 1; i < line.length; i++) {
				const [a, b] = [line[i - 1], line[i]];
				finer.push([(a[0] + b[0]) / 2 + (rnd() - 0.5) * sway, (a[1] + b[1]) / 2], b);
			}
			line = finer;
		}
		return line;
	};
	const trunk = jag([x, 0], [x + (rnd() - 0.5) * height * 0.5, height], height * 0.28);
	const out: Stroke[] = [{ width: 2.4, points: trunk }];
	for (let i = 0; i < 3; i++) {
		const at = trunk[Math.floor(trunk.length * (0.2 + rnd() * 0.55))];
		const long = height * (0.16 + rnd() * 0.22);
		out.push({ width: 1, points: jag(at, [at[0] + (rnd() < 0.5 ? -1 : 1) * long, at[1] + long * 0.9], long * 0.35) });
	}
	return out;
}

/** The sky's brightness `age` seconds after a strike: a soft rise, a weaker echo, never a strobe. */
export function flashAt(age: number): number {
	const bump = (at: number, wide: number, high: number) => high * Math.exp(-(((age - at) / wide) ** 2));
	return age > 1.4 ? 0 : bump(0.12, 0.09, 0.22) + bump(0.55, 0.22, 0.13);
}

/** The light through the window at an hour of the day: a colour to multiply with. */
export function hourTint(hour: number): [number, number, number] {
	const keys: [number, number, number, number][] = [
		[0, 0.62, 0.7, 0.95],
		[5, 0.7, 0.74, 0.98],
		[7, 1.12, 0.98, 0.86],
		[10, 1, 1, 1],
		[15, 1, 1, 1],
		[18, 1.14, 0.9, 0.74],
		[20, 0.72, 0.74, 0.98],
		[24, 0.62, 0.7, 0.95]
	];
	const i = Math.max(1, keys.findIndex((k) => k[0] >= hour));
	const [a, b] = [keys[i - 1], keys[i]];
	const k = Math.min(1, Math.max(0, (hour - a[0]) / (b[0] - a[0])));
	return [1, 2, 3].map((c) => a[c] + (b[c] - a[c]) * k) as [number, number, number];
}

export const SCALES = [1, 0.75, 0.55];
export interface Governor {
	step: number;
	/** Seconds spent falling behind, or keeping up with room to spare. */
	slow: number;
	fast: number;
}
export const newGovernor = (): Governor => ({ step: 0, slow: 0, fast: 0 });

/** Watches how far apart frames land against how far apart they were asked for, and picks the render
 *  scale: down after 3 s behind, back up only after 20 s of keeping up, so it doesn't see-saw. */
export function govern(g: Governor, gapMs: number, wantedMs: number): number {
	const s = gapMs / 1000;
	if (gapMs > wantedMs * 1.35) {
		g.slow += s;
		g.fast = 0;
	} else {
		g.fast += s;
		g.slow = Math.max(0, g.slow - s);
	}
	if (g.slow > 3 && g.step < SCALES.length - 1) {
		g.step++;
		g.slow = 0;
	} else if (g.fast > 20 && g.step > 0) {
		g.step--;
		g.fast = 0;
		// Time owed from before is not held against the new scale.
		g.slow = 0;
	}
	return SCALES[g.step];
}
