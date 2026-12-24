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

/** True when the song bursts out of a quieter stretch, at most once every 14 seconds. */
export function strikes(storm: Storm, loud: number, dt: number): boolean {
	storm.since += dt;
	const jump = loud - storm.calm;
	storm.calm += (loud - storm.calm) * Math.min(1, dt / 5);
	if (jump < 0.28 || loud < 0.55 || storm.since < 14) return false;
	storm.since = 0;
	return true;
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
