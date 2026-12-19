// The moving backgrounds behind the player view and theater mode, ported from the ambient scenes of
// Next Liner (our own additions to that build, not its upstream). Each paints one frame on a small
// canvas that is stretched to the window: the gradients are already soft, so it costs little.
export type Rgb = [number, number, number];
export const SCENE_IDS = ['aurora', 'orbs', 'blobs', 'pulse', 'mesh'] as const;
export type SceneId = (typeof SCENE_IDS)[number];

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
}
export interface SceneState {
	rings: { born: number; color: number }[];
	lastBeat: number;
	prevBass: number;
}
export const newSceneState = (): SceneState => ({ rings: [], lastBeat: -10, prevBass: 0 });

const css = (c: Rgb, a = 1) => `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${a})`;
const pal = (p: Rgb[], i: number) => p[i % p.length];

function disc(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, fill: CanvasGradient) {
	ctx.fillStyle = fill;
	ctx.beginPath();
	ctx.arc(x, y, r, 0, Math.PI * 2);
	ctx.fill();
}

function aurora({ ctx, w, h, t, palette, bass, size, intensity }: SceneArgs) {
	for (let i = 0; i < Math.min(4, palette.length); i++) {
		const baseY = h * (0.3 + i * 0.16);
		const amp = h * 0.14 * size * (1 + bass * 0.9);
		const k = 1.1 + i * 0.35;
		ctx.beginPath();
		ctx.moveTo(0, h);
		for (let x = 0; x <= w; x += Math.max(2, w / 48)) {
			const nx = x / w;
			ctx.lineTo(
				x,
				baseY +
					Math.sin(nx * Math.PI * 2 * k + t * (0.45 + i * 0.17) + i * 1.7) * amp +
					Math.sin(nx * Math.PI * 5 + t * 0.7 + i) * amp * 0.28
			);
		}
		ctx.lineTo(w, h);
		ctx.closePath();
		const g = ctx.createLinearGradient(0, baseY - amp * 1.4, 0, baseY + h * 0.35);
		const c = pal(palette, i);
		g.addColorStop(0, css(c, 0));
		g.addColorStop(0.35, css(c, 0.55 * intensity));
		g.addColorStop(1, css(c, 0));
		ctx.fillStyle = g;
		ctx.fill();
	}
}

/** Glass orbs: a soft body, a highlight and a thin rim, drifting on slow loops. */
function orbs({ ctx, w, h, t, palette, bass, size, intensity }: SceneArgs) {
	for (let i = 0; i < 6; i++) {
		const c = pal(palette, i);
		const x = w * (0.5 + 0.36 * Math.sin(t * (0.13 + i * 0.037) + i * 2.1));
		const y = h * (0.5 + 0.34 * Math.cos(t * (0.11 + i * 0.043) + i * 1.3));
		const r = Math.min(w, h) * (0.14 + (i % 3) * 0.05) * size * (1 + bass * (0.25 + (i % 2) * 0.2));
		const g = ctx.createRadialGradient(x - r * 0.3, y - r * 0.35, r * 0.05, x, y, r);
		g.addColorStop(0, css([Math.min(255, c[0] + 90), Math.min(255, c[1] + 90), Math.min(255, c[2] + 90)], 0.75 * intensity));
		g.addColorStop(0.45, css(c, 0.5 * intensity));
		g.addColorStop(1, css(c, 0));
		disc(ctx, x, y, r, g);
		ctx.strokeStyle = `rgba(255,255,255,${0.16 * intensity})`;
		ctx.lineWidth = Math.max(1, r * 0.03);
		ctx.beginPath();
		ctx.arc(x, y, r * 0.82, 0, Math.PI * 2);
		ctx.stroke();
	}
}

/** Large soft shapes that swell with the low end and slide past each other. */
function blobs({ ctx, w, h, t, palette, bass, level, size, intensity }: SceneArgs) {
	for (let i = 0; i < 7; i++) {
		const c = pal(palette, i);
		const a = t * (0.18 + (i % 4) * 0.05) + i * 1.9;
		const x = w * (0.5 + 0.42 * Math.sin(a) * Math.cos(a * 0.37 + i));
		const y = h * (0.5 + 0.4 * Math.cos(a * 0.8 + i * 0.6));
		const r = Math.min(w, h) * (0.2 + (i % 3) * 0.06) * size * (1 + bass * 0.5 + level * 0.25);
		const g = ctx.createRadialGradient(x, y, 0, x, y, r);
		g.addColorStop(0, css(c, 0.85 * intensity));
		g.addColorStop(0.55, css(c, 0.35 * intensity));
		g.addColorStop(1, css(c, 0));
		disc(ctx, x, y, r, g);
	}
}

/** Rings leave the centre on every beat and fade as they widen. */
function pulse({ ctx, w, h, t, palette, bass, size, intensity, state }: SceneArgs) {
	const beat = bass > 0.38 && bass - state.prevBass > 0.05 && t - state.lastBeat > 0.28;
	state.prevBass = bass;
	// An idle ring now and then keeps it alive when nothing is playing.
	if (beat || t - state.lastBeat > 2.6) {
		state.rings.push({ born: t, color: state.rings.length });
		state.lastBeat = t;
		if (state.rings.length > 8) state.rings.shift();
	}
	const x = w / 2;
	const y = h / 2;
	const max = Math.hypot(w, h) / 2;
	state.rings = state.rings.filter((r) => t - r.born < 3.2);
	for (const ring of state.rings) {
		const age = (t - ring.born) / 3.2;
		const radius = max * age ** 0.7;
		const c = pal(palette, ring.color);
		const g = ctx.createRadialGradient(x, y, Math.max(0, radius - 40 * size), x, y, radius + 40 * size);
		g.addColorStop(0, css(c, 0));
		g.addColorStop(0.5, css(c, (1 - age) * 0.7 * intensity));
		g.addColorStop(1, css(c, 0));
		disc(ctx, x, y, radius + 40 * size, g);
	}
	const core = ctx.createRadialGradient(x, y, 0, x, y, Math.min(w, h) * (0.2 + bass * 0.2) * size);
	core.addColorStop(0, css(pal(palette, 0), 0.55 * intensity));
	core.addColorStop(1, css(pal(palette, 0), 0));
	ctx.fillStyle = core;
	ctx.fillRect(0, 0, w, h);
}

/** A mesh gradient: four colour points wandering across the picture, each faint so the mix stays
 *  colourful instead of washing out. */
function mesh({ ctx, w, h, t, palette, bass, size, intensity }: SceneArgs) {
	for (let i = 0; i < 4; i++) {
		const c = pal(palette, i);
		const x = w * (0.5 + 0.45 * Math.sin(t * (0.09 + i * 0.03) + i * 1.57));
		const y = h * (0.5 + 0.45 * Math.cos(t * (0.08 + i * 0.025) + i * 2.4));
		const g = ctx.createRadialGradient(x, y, 0, x, y, Math.max(w, h) * 0.55 * size * (1 + bass * 0.18));
		g.addColorStop(0, css(c, 0.42 * intensity));
		g.addColorStop(1, css(c, 0));
		ctx.fillStyle = g;
		ctx.fillRect(0, 0, w, h);
	}
}

const SCENES: Record<SceneId, (a: SceneArgs) => void> = { aurora, orbs, blobs, pulse, mesh };

export function drawScene(scene: SceneId, args: SceneArgs): void {
	args.ctx.clearRect(0, 0, args.w, args.h);
	// Light adds up, so overlaps glow rather than cover each other.
	args.ctx.globalCompositeOperation = 'lighter';
	SCENES[scene](args);
	args.ctx.globalCompositeOperation = 'source-over';
}
