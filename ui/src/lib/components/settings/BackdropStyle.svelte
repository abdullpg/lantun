<script lang="ts">
	// The backgrounds picked in Settings > Themes, shared by the player view and theater mode ('auto'
	// is each view's own wash and is drawn there, 'off' draws nothing). The picked one sits on the
	// cover's own wash, so it keeps that light. Scenes are painted 30 times a second, at the screen's
	// own resolution, and follow what plays.
	import { untrack } from 'svelte';
	import { playback } from '$lib/player/player.svelte';
	import { view } from '$lib/system/video.svelte';
	import { appearance, motionMs, type Backdrop } from '$lib/theme/theme.svelte';
	import { COVER_GRID, SCENE_IDS, drawScene, newSceneState, type Rgb, type SceneId } from '$lib/rain/scenes';
	import CoverLight from '../player/CoverLight.svelte';
	import RainGlass from '../scene/RainGlass.svelte';
	import { subscribeSpectrum } from '$lib/audio/spectrum.svelte';
	import { meanBetween } from '$lib/audio/viz';
	import { isMissingThumb, thumb } from '$lib/library/thumb';

	let { kind, aurora, live }: { kind: Backdrop; aurora: string[]; live: boolean } = $props();

	// The full-size cover, stepping down once for a video that has no large thumbnail.
	let large = $state(true);
	$effect(() => {
		playback.now?.thumbnail;
		large = true;
	});
	const art = $derived(large ? thumb(playback.now?.thumbnail, 1920) : playback.now?.thumbnail);
	const scene = $derived(SCENE_IDS.includes(kind as SceneId) ? (kind as SceneId) : null);
	let canvas: HTMLCanvasElement | undefined = $state();

	// Reused scratch canvases so per-track colour/cover reads never allocate fresh native buffers.
	let rgbCtx: CanvasRenderingContext2D | null | undefined;
	/** Any CSS colour (hsl, color-mix, oklch) as RGB: let the engine resolve it, then read a pixel. */
	function toRgb(colour: string, probe: HTMLElement): Rgb {
		if (rgbCtx === undefined) {
			const c = document.createElement('canvas');
			c.width = c.height = 1;
			rgbCtx = c.getContext('2d', { willReadFrequently: true });
		}
		if (!rgbCtx) return [0, 0, 0];
		probe.style.color = colour;
		rgbCtx.fillStyle = '#000';
		rgbCtx.fillStyle = getComputedStyle(probe).color;
		rgbCtx.fillRect(0, 0, 1, 1);
		const [r, g, b] = rgbCtx.getImageData(0, 0, 1, 1).data;
		return [r, g, b];
	}

	let halftoneCtx: CanvasRenderingContext2D | null | undefined;
	function getHalftoneCtx(): CanvasRenderingContext2D | null {
		if (halftoneCtx === undefined) {
			const c = document.createElement('canvas');
			c.width = c.height = COVER_GRID;
			halftoneCtx = c.getContext('2d', { willReadFrequently: true });
		}
		return halftoneCtx;
	}

	// Kept across tracks, so a new cover's colours are glided to rather than cut to.
	let shown: Rgb[] = [];
	let target: Rgb[] = [];
	let repaintStill: (() => void) | null = null;
	$effect(() => {
		if (!canvas) return;
		const [a, b, c] = aurora.map((colour) => toRgb(colour, canvas!));
		target = [a, b, c, a.map((v, i) => (v + b[i]) / 2) as Rgb];
		if (!shown.length || !motionMs(1) || appearance.motion !== 'full') {
			shown = target.map((x) => [...x] as Rgb);
			repaintStill?.();
		}
	});

	// The bass feed. Not tied to `live`: a pause must not rebuild the player's filter chain.
	let db: number[] | null = null;
	$effect(() => {
		if (scene && motionMs(1)) return subscribeSpectrum((bands) => (db = bands));
	});

	// The cover's pixels for `halftone`, read once per track.
	let cover: Uint8ClampedArray | null = null;
	let coverRead = $state(0);
	$effect(() => {
		const url = kind === 'halftone' ? thumb(playback.now?.thumbnail, 226) : undefined;
		cover = null;
		if (!url) return;
		let alive = true;
		const img = new Image();
		img.crossOrigin = 'anonymous';
		img.src = url;
		img
			.decode()
			.then(() => {
				const ctx = getHalftoneCtx();
				if (!ctx || !alive) return;
				ctx.clearRect(0, 0, COVER_GRID, COVER_GRID);
				// The square in the middle of a wide video thumbnail.
				const side = Math.min(img.naturalWidth, img.naturalHeight);
				ctx.drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, 0, 0, COVER_GRID, COVER_GRID);
				cover = ctx.getImageData(0, 0, COVER_GRID, COVER_GRID).data;
				coverRead++;
			})
			.catch(() => {}); // offline or tainted: the dots fall off from the middle instead
		return () => {
			alive = false;
		};
	});

	// Still-mode repaint when cover pixels or static scene sliders change, without restarting the effect.
	$effect(() => {
		void [coverRead, appearance.sceneIntensity, appearance.sceneSize];
		if (!motionMs(1) || appearance.motion !== 'full') repaintStill?.();
	});

	// Kept across pauses and resumes, so the picture carries on instead of starting over.
	const sceneState = newSceneState();
	let clock = 0;
	let bass = 0;
	let level = 0;
	const unit = (v: number) => Math.min(1, Math.max(0, v)) || 0;

	$effect(() => {
		const el = canvas;
		const id = scene;
		const ctx = el?.getContext('2d');
		if (!el || !id || !ctx) return;
		let last = 0;
		let raf = 0;

		// `live` is read per frame: paused keeps a slow drift, so the picture never freezes.
		function paint(now: number) {
			const dt = last ? Math.min(0.1, (now - last) / 1000) : 0.033;
			last = now;
			clock += dt * (0.25 + (appearance.sceneSpeed / 100) * 1.9) * (live ? 1 : 0.35);
			const k = 1 - Math.exp(-dt / 0.4);
			shown = shown.map((c, i) => c.map((v, j) => v + (target[i][j] - v) * k) as Rgb);
			const heard = live ? db : null;
			const low = heard ? unit((meanBetween(heard, 40, 160) + 50) / 38) : 0;
			const all = heard ? unit((meanBetween(heard, 40, 12000) + 55) / 40) : 0;
			bass += (low - bass) * (low > bass ? 0.6 : 0.15);
			level += (all - level) * 0.2;
			const scale = Math.min(2, window.devicePixelRatio || 1);
			const w = Math.max(32, Math.round(el!.clientWidth * scale));
			const h = Math.max(18, Math.round(el!.clientHeight * scale));
			if (el!.width !== w || el!.height !== h) {
				el!.width = w;
				el!.height = h;
			}
			if (!shown.length) return;
			drawScene(id!, {
				ctx: ctx!,
				w,
				h,
				t: clock,
				palette: shown,
				bass,
				level,
				size: 0.6 + appearance.sceneSize / 100,
				intensity: 0.25 + (appearance.sceneIntensity / 100) * 0.75,
				state: sceneState,
				bands: heard,
				cover
			});
		}
		function frame(now: number) {
			raf = requestAnimationFrame(frame);
			if (now - last >= 32 && !document.hidden && view.visible) paint(now);
		}
		// Calm, off and reduced motion get one still picture, repainted on resize or palette/cover changes.
		const running = !!motionMs(1) && appearance.motion === 'full';
		if (running) {
			raf = requestAnimationFrame(frame);
		} else {
			const drawStill = () => {
				if (target.length) shown = target.map((x) => [...x] as Rgb);
				paint(performance.now());
			};
			repaintStill = drawStill;
			untrack(drawStill);
		}
		const ro = new ResizeObserver(() => {
			if (!running) repaintStill?.();
		});
		ro.observe(el);
		return () => {
			repaintStill = null;
			ro.disconnect();
			cancelAnimationFrame(raf);
		};
	});
</script>

<div class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
	{#if appearance.artworkBackground && (scene || kind === 'cover')}
		<CoverLight />
	{/if}
	{#if kind === 'cover' && art}
		<img
			src={art}
			alt=""
			onerror={() => (large = false)}
			onload={(e) => isMissingThumb(e) && (large = false)}
			class="absolute inset-0 h-full w-full object-cover opacity-45"
		/>
	{:else if kind === 'rain'}
		<RainGlass {live} />
	{:else if scene}
		<canvas bind:this={canvas} class="absolute inset-0 h-full w-full opacity-80"></canvas>
	{/if}
</div>