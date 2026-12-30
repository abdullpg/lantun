// The playing cover as light for the room it is shown in: its own colour, and a blurred wash of it.
// Theater mode and the player view paint both as their backdrop, and share the bakes below, so
// opening one from the other costs nothing.
//
// PERFORMANCE: the wash is baked ONCE per track into a small canvas and then upscaled by CSS. A live
// `filter: blur()` on a full-screen element is re-run for the damaged region on every repaint,
// which is what made theater mode crawl; a bitmap upscale is something the compositor does for
// free. Depth comes from radial gradients, which are painted fills and cost nothing.
import { artworkAccent } from './artcolor';
import { hexToHsv } from './color';
import { playback } from '../player/player.svelte';
import { thumb } from '../library/thumb';
import { blur, saturate } from '../rain/wash';

// Same CORS story as artcolor: googleusercontent and ytimg send `access-control-allow-origin: *`,
// and a host that doesn't taints the canvas, throws on toDataURL, and lands in the same `null`.
// Bounded: insertion-order eviction, the house pattern from `pagecache.ts`. A long listening
// session is exactly the case that used to keep one base64 PNG (and the CSS image resource WebKit
// decodes from it) per cover for the life of the view.
const MAX_WASHES = 8;
type Wash = { url: string; lo: number; hi: number };
const washes = new Map<string, Wash>();

// 160px square, blurred at 28px. The size matters in both directions: too small (an earlier
// version used 48) and the upscale to a 1080p-plus screen is 40x, where bilinear interpolation
// draws its own diamond pattern over whatever the cover was; too big and the one-time blur
// starts to cost something. At 160 the source is already smooth, so the upscale has nothing to
// invent. Saturation goes up in the same pass because a heavy blur averages colour away.
// PNG, not JPEG: at this size lossless costs a few KB, and JPEG's 8x8 blocks on a 160px buffer
// arrive on screen as 8x8 *tiles* once CSS has stretched them across the window.
const WASH = 160;
const WASH_BLUR = 28;
// Reused scratch canvas so every track change does not allocate a new native 160x160 backing store.
let washScratch: { canvas: HTMLCanvasElement; ctx: CanvasRenderingContext2D } | null | undefined;
function getWashScratch() {
	if (washScratch === undefined) {
		const canvas = document.createElement('canvas');
		canvas.width = canvas.height = WASH;
		const ctx = canvas.getContext('2d', { willReadFrequently: true });
		washScratch = ctx ? { canvas, ctx } : null;
	}
	return washScratch;
}

async function bake(url: string): Promise<Wash | null> {
	try {
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.src = url;
		await img.decode();
		const scratch = getWashScratch();
		if (!scratch) return null;
		const { canvas, ctx } = scratch;
		ctx.clearRect(0, 0, WASH, WASH);
		ctx.imageSmoothingQuality = 'high';
		ctx.drawImage(img, 0, 0, WASH, WASH);
		const data = ctx.getImageData(0, 0, WASH, WASH);
		blur(data.data, WASH, WASH_BLUR);
		const { lo, hi } = saturate(data.data, 1.5);
		ctx.putImageData(data, 0, 0);
		return { url: canvas.toDataURL('image/png'), lo, hi };
	} catch {
		return null; // offline, 404, throttled, tainted: the mesh is the backdrop on its own
	}
}

/** Follows the playing track for as long as the calling component lives (call it during init).
 *  While `on` is false nothing is read or baked, and the room is the theme's own hue. */
export function artRoom(on: () => boolean = () => true) {
	// The cover's own colour, read here directly rather than through the "adapt colors to artwork"
	// setting: that setting repaints the whole app, this is one view lit by one album.
	let accent = $state<string | null>(null);
	$effect(() => {
		const url = on() ? thumb(playback.now?.thumbnail, 120) : undefined;
		if (!url) {
			accent = null;
			return;
		}
		let alive = true;
		artworkAccent(url).then((hex) => {
			if (alive) accent = hex;
		});
		return () => {
			alive = false;
		};
	});

	let wash = $state<Wash | null>(null);
	$effect(() => {
		const url = on() ? thumb(playback.now?.thumbnail, 400) : undefined;
		if (!url) {
			wash = null;
			return;
		}
		const hit = washes.get(url);
		if (hit !== undefined) {
			wash = hit;
			return;
		}
		let alive = true;
		bake(url).then((baked) => {
			if (!alive) return;
			if (!baked) {
				wash = null;
				return;
			}
			if (washes.size >= MAX_WASHES && !washes.has(url)) {
				const oldest = washes.keys().next().value;
				if (oldest !== undefined) washes.delete(oldest);
			}
			washes.set(url, baked);
			wash = baked;
		});
		return () => {
			alive = false;
		};
	});

	// Falls back to the theme's own accent hue, so a greyscale cover (or a cover that hasn't been
	// read yet) still gets a lit room rather than a flat one.
	const hue = $derived(accent ? (hexToHsv(accent)?.h ?? null) : null);
	// Three blobs off one hue, a few degrees apart, never the complement: a hue 55-60 degrees away turned
	// an orange cover into green and magenta patches. Lightness and position make it look lit.
	const mesh = $derived.by(() => {
		if (hue === null) {
			// No cover hue: the theme's own --primary, as three tints of one colour.
			const p = (pct: number) => `color-mix(in oklab, var(--primary) ${pct}%, transparent)`;
			return [
				`radial-gradient(70% 60% at 12% 18%, ${p(34)}, transparent 68%)`,
				`radial-gradient(60% 55% at 88% 82%, ${p(28)}, transparent 68%)`,
				`radial-gradient(55% 50% at 72% 8%, ${p(20)}, transparent 70%)`
			].join(',');
		}
		const h = hue;
		const a = (deg: number) => (h + deg + 360) % 360;
		return [
			`radial-gradient(70% 60% at 12% 18%, hsl(${a(0)} 72% 48% / 0.34), transparent 68%)`,
			`radial-gradient(60% 55% at 88% 82%, hsl(${a(14)} 66% 42% / 0.28), transparent 68%)`,
			`radial-gradient(55% 50% at 72% 8%, hsl(${a(-16)} 60% 50% / 0.2), transparent 70%)`
		].join(',');
	});
	// The light the cover sits in. A radial gradient, deliberately: this is the shape a big soft
	// box-shadow would draw, at no filter cost.
	const glow = $derived(
		`radial-gradient(closest-side, ${
			hue === null ? 'color-mix(in oklab, var(--primary) 50%, transparent)' : `hsl(${hue} 80% 55% / 0.5)`
		}, transparent)`
	);

	// Theater's aurora: the same three hues as the mesh, as separate colours to move about.
	const aurora = $derived(
		hue === null
			? [44, 34, 26].map((pct) => `color-mix(in oklab, var(--primary) ${pct}%, transparent)`)
			: [
					`hsl(${hue} 85% 55% / 0.42)`,
					`hsl(${(hue + 16) % 360} 74% 48% / 0.34)`,
					`hsl(${(hue + 344) % 360} 70% 56% / 0.3)`
				]
	);

	// How strong the wash may be before text over it stops reading. On a dark theme its brightest
	// spot may lift the room to about 20% grey at most, on a light one its darkest may pull it down
	// to about 85%. A dim cover on a dark theme keeps the view's own cap, a white one drops to a
	// tint, and the other way round on a light theme. Each view takes `min(its cap, var)` per mode,
	// so the light/dark split stays in its markup.
	// ponytail: 0.2 and 0.15 hold dim lyric lines near 3:1 over the worst cover in the default
	// themes; raise them if the washes look too faint, lower them if a theme's dim lines stop reading.
	const washVars = $derived.by(() => {
		const fit = (room: number, over: number) =>
			Math.min(1, room / Math.max(over, 0.01)).toFixed(3);
		return `--wash-dark:${fit(0.2, wash?.hi ?? 0)};--wash-light:${fit(0.15, 1 - (wash?.lo ?? 1))}`;
	});

	return {
		/** The baked wash as a data URL, or null until it is ready (or if the cover can't be read). */
		get wash() {
			return wash?.url ?? null;
		},
		/** `--wash-dark` / `--wash-light`: the most opacity the wash can take on each kind of theme. */
		get washVars() {
			return washVars;
		},
		/** The cover's own colour as hex, `null` for a greyscale or unread cover. */
		get accent() {
			return accent;
		},
		get mesh() {
			return mesh;
		},
		get aurora() {
			return aurora;
		},
		get glow() {
			return glow;
		},
		/** The cover's hue as a CSS colour, the theme's accent without one. */
		get tint() {
			return hue === null ? 'var(--primary)' : `hsl(${hue} 70% 48%)`;
		}
	};
}