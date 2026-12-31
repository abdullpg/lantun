// The moving backgrounds behind the player view and theater mode. Each is a way sound actually
// leaves a mark, or the cover itself: ridgelines, a screen print, a record's groove, sand on a
// vibrating plate. All are lines and dots, painted at the screen's own resolution.
export type Rgb = [number, number, number];
export const SCENE_IDS = ['ridges', 'halftone', 'groove', 'sand'] as const;
export type SceneId = (typeof SCENE_IDS)[number];
/** The cover as `halftone` reads it: this many pixels square, RGBA. */
export const COVER_GRID = 96;

export interface SceneArgs {
	ctx: CanvasRenderingContext2D;
	w: number;
	h: number;
	/** Seconds, already scaled by the speed setting. */
	t: number;
	palette: Rgb[];
	/** Low end and overall level, 0..1. */
	bass: number;
	level: number;
	/** 0.6..1.6 */
	size: number;
	/** 0.25..1 */
	intensity: number;
	state: SceneState;
	/** The playing audio's band levels in dB, low to high. `drawScene` hands the scenes them as
	 *  0..1 against this song's own loudness (`fit`). */
	bands?: number[] | null;
	/** The cover, `COVER_GRID` square, for `halftone`. */
	cover?: Uint8ClampedArray | null;
}
export interface SceneState {
	/** The loudest the song has recently been, in tilted dB. */
	peak: number;
	/** `ridges`: what was heard, oldest first. */
	rows: number[][];
	lastRow: number;
	/** `groove`: the loudness cut so far, newest last, and how many were ever cut. */
	cuts: number[];
	cut: number;
	lastCut: number;
	/** `sand`: x,y pairs (x in plate heights), and the plate's two mode numbers. */
	grains: Float32Array | null;
	mode: number;
	modeAt: number;
}
export const newSceneState = (): SceneState => ({
	peak: QUIETEST,
	rows: [],
	lastRow: 0,
	cuts: [],
	cut: 0,
	lastCut: 0,
	grains: null,
	mode: 0,
	modeAt: 0
});

const css = (c: Rgb, a = 1) => `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${a})`;
const pal = (p: Rgb[], i: number) => p[i % p.length];
const lift = (c: Rgb, by: number): Rgb => c.map((v) => v + (255 - v) * by) as Rgb;
const unit = (v: number) => Math.min(1, Math.max(0, v));

/** How far under the recent peak still shows, and the lowest that peak may sink, so hiss in a
 *  silence isn't blown up into a picture. */
const RANGE = 34;
const QUIETEST = -38;

/** Band levels as 0..1 that move with any song. Music carries far less energy up high (about 4.5 dB
 *  less per octave), so the highs are lifted to match; then each is read against the loudest the song
 *  has recently been, so a quiet master moves as much as a loud one and neither sits pinned. */
export function fit(bands: number[], state: SceneState): number[] {
	// A band with next to nothing in it is silence, and the tilt must not lift it into view.
	const tilted = bands.map((db, i) => (db <= -80 ? -90 : db + 4.5 * Math.log2(1000 / 20) * (i / Math.max(1, bands.length - 1) - 0.5) * 2));
	state.peak = Math.max(QUIETEST, state.peak - 0.12, ...tilted);
	return tilted.map((db) => unit((db - (state.peak - RANGE)) / RANGE));
}

/** The level at `at` (0 lowest note, 1 highest), between the fitted bands. */
function heard(notes: number[], at: number): number {
	const x = at * (notes.length - 1);
	const lo = Math.floor(x);
	return notes[lo] + (notes[Math.min(notes.length - 1, lo + 1)] - notes[lo]) * (x - lo);
}

const ROWS = 30;
const POINTS = 72;
const ROW_EVERY = 0.16;

/** The last few seconds of the song as stacked ridgelines, the newest in front. Each row is the
 *  spectrum as it was, bass in the middle and treble to both sides, and hides what is behind it. */
function ridges({ ctx, w, h, t, palette, bands, size, intensity, state }: SceneArgs) {
	const row = () =>
		Array.from({ length: POINTS }, (_, i) => {
			const from = Math.abs(i / (POINTS - 1) - 0.5) * 2;
			const taper = (1 - from ** 2) ** 1.5;
			if (!bands?.length) return taper * 0.05 * (1 + Math.sin(i * 0.9 + t * 2.3) * Math.sin(i * 0.37 - t));
			return taper * heard(bands, from) ** 2;
		});
	if (t - state.lastRow >= ROW_EVERY || !state.rows.length) {
		state.rows.push(row());
		if (state.rows.length > ROWS) state.rows.shift();
		state.lastRow = t;
	}
	const gap = (h * 0.72) / ROWS;
	const slide = unit((t - state.lastRow) / ROW_EVERY);
	const left = w * 0.04;
	const step = (w * 0.92) / (POINTS - 1);
	ctx.lineWidth = Math.max(1, h / 620);
	ctx.lineJoin = 'round';
	for (let r = 0; r < state.rows.length; r++) {
		const age = state.rows.length - 1 - r + slide;
		const base = h * 0.92 - age * gap;
		const line = state.rows[r];
		const y = (i: number) => base - line[i] * h * 0.2 * size;
		const trace = () => {
			ctx.beginPath();
			ctx.moveTo(left, y(0));
			for (let i = 1; i < POINTS - 1; i++)
				ctx.quadraticCurveTo(left + i * step, y(i), left + (i + 0.5) * step, (y(i) + y(i + 1)) / 2);
			ctx.lineTo(left + (POINTS - 1) * step, y(POINTS - 1));
		};
		// Erase under this ridge, so the older ones pass behind it. Then the line alone.
		trace();
		ctx.lineTo(left + (POINTS - 1) * step, base + gap * 3);
		ctx.lineTo(left, base + gap * 3);
		ctx.closePath();
		ctx.globalCompositeOperation = 'destination-out';
		ctx.fillStyle = '#000';
		ctx.fill();
		ctx.globalCompositeOperation = 'source-over';
		trace();
		ctx.strokeStyle = css(lift(pal(palette, r >> 2), 0.25), intensity * Math.max(0.08, 1 - age / ROWS));
		ctx.stroke();
	}
}

/** The cover as a screen print: dots on a grid, fat where the picture is light, breathing with the
 *  low end in a slow wave from the middle. */
function halftone({ ctx, w, h, t, palette, cover, bass, size, intensity }: SceneArgs) {
	const cell = Math.max(5, (w / 120) * size);
	// The square cover fills the window: scaled to the longer side, the other cropped evenly.
	const side = Math.max(w, h) * (1.04 + 0.04 * Math.sin(t * 0.11));
	const ox = (w - side) / 2;
	const oy = (h - side) / 2;
	const inks = [pal(palette, 2), pal(palette, 0), lift(pal(palette, 1), 0.55)];
	const dots: [number, number, number][][] = [[], [], []];
	for (let y = cell / 2, line = 0; y < h; y += cell * 0.87, line++) {
		for (let x = line % 2 ? cell : cell / 2; x < w; x += cell) {
			let light: number;
			if (cover) {
				const cx = Math.min(COVER_GRID - 1, Math.floor(((x - ox) / side) * COVER_GRID));
				const cy = Math.min(COVER_GRID - 1, Math.floor(((y - oy) / side) * COVER_GRID));
				const i = (cy * COVER_GRID + cx) * 4;
				light = (0.299 * cover[i] + 0.587 * cover[i + 1] + 0.114 * cover[i + 2]) / 255;
			} else light = 1 - Math.hypot(x - w / 2, y - h / 2) / Math.hypot(w / 2, h / 2);
			const wave = 1 + bass * 0.35 * Math.sin(Math.hypot(x - w / 2, y - h / 2) / (cell * 5) - t * 3);
			const radius = Math.min(cell * 0.56, cell * 0.52 * Math.sqrt(light) * wave);
			if (radius > cell * 0.1) dots[light > 0.66 ? 2 : light > 0.33 ? 1 : 0].push([x, y, radius]);
		}
	}
	for (let band = 0; band < 3; band++) {
		ctx.beginPath();
		for (const [x, y, radius] of dots[band]) {
			ctx.moveTo(x + radius, y);
			ctx.arc(x, y, radius, 0, Math.PI * 2);
		}
		ctx.fillStyle = css(inks[band], (0.45 + band * 0.2) * intensity);
		ctx.fill();
	}
}

const PER_TURN = 240;
const TURNS = 28;
const CUTS_PER_SEC = 90;

/** A record being cut: the loudness of each moment is written into one spiral groove, which turns
 *  outward from the label as the song goes on. */
function groove({ ctx, w, h, t, palette, level, size, intensity, state }: SceneArgs) {
	// Before anything is heard the record is pressed already, a quiet groove rather than a blank.
	while (state.cuts.length < PER_TURN * TURNS) state.cuts.push(0.1 + 0.08 * Math.sin(state.cuts.length * 0.013));
	const due = Math.min(PER_TURN / 4, Math.floor((t - state.lastCut) * CUTS_PER_SEC));
	if (due > 0) {
		for (let i = 0; i < due; i++) {
			const at = state.cut++;
			state.cuts.push(level * (0.55 + 0.45 * Math.sin(at * 0.21) * Math.sin(at * 0.047)));
		}
		state.cuts.splice(0, state.cuts.length - PER_TURN * TURNS);
		state.lastCut = t;
	}
	const cx = w * 0.5;
	const cy = h * 0.5;
	const inner = Math.min(w, h) * 0.12;
	const gap = ((Math.hypot(w, h) / 2 - inner) / TURNS) * (0.7 + size * 0.3);
	const turned = (state.cut / PER_TURN) * Math.PI * 2;
	ctx.lineWidth = Math.max(1, h / 520);
	for (let turn = 0; turn < TURNS; turn++) {
		ctx.beginPath();
		for (let i = 0; i <= PER_TURN; i++) {
			const age = turn * PER_TURN + i;
			const loud = state.cuts[Math.max(0, state.cuts.length - 1 - age)];
			const wiggle = Math.sin((state.cut - age) * 0.9);
			const radius = inner + (age / PER_TURN) * gap + wiggle * loud * gap * 0.75;
			const angle = turned - (age / PER_TURN) * Math.PI * 2;
			const x = cx + Math.cos(angle) * radius;
			const y = cy + Math.sin(angle) * radius;
			if (i) ctx.lineTo(x, y);
			else ctx.moveTo(x, y);
		}
		ctx.strokeStyle = css(lift(pal(palette, turn >> 3), 0.2), intensity * (0.75 - (0.6 * turn) / TURNS));
		ctx.stroke();
	}
}

const GRAINS = 7000;
/** The plate's figures, simplest first: low notes draw few lines, high notes many. */
const MODES: [number, number][] = [[1, 2], [2, 3], [1, 4], [3, 4], [2, 5], [4, 5], [3, 7], [5, 6]];

/** Sand on a vibrating plate (Chladni's figures): grains are thrown where the plate moves and come
 *  to rest on its still lines. The dominant note picks the figure. */
function sand({ ctx, w, h, t, palette, bands, bass, size, intensity, state }: SceneArgs) {
	const wide = h > 0 ? w / h : 1;
	const shake = (steps: number, force: number) => {
		const [n, m] = MODES[state.mode];
		const g = state.grains!;
		for (let s = 0; s < steps; s++) {
			for (let i = 0; i < g.length; i += 2) {
				const a = Math.PI * g[i];
				const b = Math.PI * g[i + 1];
				const moves = Math.abs(Math.cos(n * a) * Math.cos(m * b) - Math.cos(m * a) * Math.cos(n * b));
				const hop = moves * force + 0.0006;
				g[i] = Math.min(wide, Math.max(0, g[i] + (Math.random() - 0.5) * hop));
				g[i + 1] = unit(g[i + 1] + (Math.random() - 0.5) * hop);
			}
		}
	};
	if (!state.grains) {
		state.grains = new Float32Array(GRAINS * 2);
		for (let i = 0; i < GRAINS * 2; i += 2) {
			state.grains[i] = Math.random() * wide;
			state.grains[i + 1] = Math.random();
		}
		state.modeAt = t;
		// Annealing cepat (40 langkah) agar pola sudah terbentuk pada frame pertama tanpa stutter panjang.
		for (let i = 0; i < 40; i++) shake(1, 0.11 * (0.18 / 0.11) ** (i / 39));
	}
	// A new figure needs a moment to form: no sooner than every 5 s, and every 9 s with no sound.
	if (t - state.modeAt > (bands?.length ? 5 : 9)) {
		let next = (state.mode + 1) % MODES.length;
		if (bands?.length) {
			const loudest = bands.indexOf(Math.max(...bands));
			next = Math.min(MODES.length - 1, Math.floor((loudest / bands.length) * MODES.length * 1.6));
		}
		if (next !== state.mode) state.mode = next;
		state.modeAt = t;
	}
	shake(3, 0.007 + bass * 0.016);
	const g = state.grains;
	const dot = Math.max(1.5, (h / 300) * size);
	ctx.beginPath();
	for (let i = 0; i < g.length; i += 2) ctx.rect((g[i] / wide) * w, g[i + 1] * h, dot, dot);
	ctx.fillStyle = css(lift(pal(palette, 0), 0.6), intensity);
	ctx.fill();
}

const SCENES: Record<SceneId, (a: SceneArgs) => void> = { ridges, halftone, groove, sand };

export function drawScene(scene: SceneId, args: SceneArgs): void {
	if (args.w < 1 || args.h < 1) return;
	args.ctx.clearRect(0, 0, args.w, args.h);
	args.ctx.globalCompositeOperation = 'source-over';
	const bands = args.bands?.length ? fit(args.bands, args.state) : null;
	const level = bands ? unit((bands.reduce((a, b) => a + b, 0) / bands.length - 0.2) * 2) : args.level;
	SCENES[scene]({ ...args, bands, level });
}