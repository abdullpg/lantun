<script lang="ts">
	// The backgrounds picked in Settings > Themes, shared by the player view and theater mode ('auto'
	// is each view's own wash and is drawn there, 'off' draws nothing). Scenes are painted on a canvas
	// a quarter of the window wide, 30 times a second, and follow the bass of what plays.
	// ponytail: no blur pass. WebKit's 2D canvas has no `filter`, and a CSS blur over the window is
	// what theater mode bans; the upscaled small canvas is soft enough.
	import { playback } from '$lib/player.svelte';
	import { view } from '$lib/video.svelte';
	import { appearance, motionMs, type Backdrop } from '$lib/theme.svelte';
	import { SCENE_IDS, drawScene, newSceneState, type Rgb, type SceneId } from '$lib/scenes';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { meanBetween } from '$lib/viz';
	import { thumb } from '$lib/thumb';

	let { kind, aurora, live }: { kind: Backdrop; aurora: string[]; live: boolean } = $props();

	const art = $derived(thumb(playback.now?.thumbnail, 720));
	const scene = $derived(SCENE_IDS.includes(kind as SceneId) ? (kind as SceneId) : null);
	let canvas: HTMLCanvasElement | undefined = $state();

	/** Any CSS colour (hsl, color-mix, oklch) as RGB: let the engine resolve it, then read a pixel. */
	function toRgb(colour: string, probe: HTMLElement): Rgb {
		const one = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
		probe.style.color = colour;
		one.fillStyle = getComputedStyle(probe).color;
		one.fillRect(0, 0, 1, 1);
		const [r, g, b] = one.getImageData(0, 0, 1, 1).data;
		return [r, g, b];
	}

	// Kept across tracks, so a new cover's colours are glided to rather than cut to.
	let shown: Rgb[] = [];
	let target: Rgb[] = [];
	$effect(() => {
		if (!canvas) return;
		const [a, b, c] = aurora.map((colour) => toRgb(colour, canvas!));
		target = [a, b, c, a.map((v, i) => (v + b[i]) / 2) as Rgb];
		if (!shown.length) shown = target.map((x) => [...x] as Rgb);
	});

	// The bass feed. Not tied to `live`: a pause must not rebuild the player's filter chain.
	let db: number[] | null = null;
	$effect(() => {
		if (scene && motionMs(1)) return subscribeSpectrum((bands) => (db = bands));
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
			const w = Math.max(32, Math.round(el!.clientWidth / 4));
			const h = Math.max(18, Math.round(el!.clientHeight / 4));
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
				state: sceneState
			});
		}
		function frame(now: number) {
			raf = requestAnimationFrame(frame);
			if (now - last >= 32 && !document.hidden && view.visible) paint(now);
		}
		// Calm, off and reduced motion get one still picture.
		if (motionMs(1) && appearance.motion === 'full') raf = requestAnimationFrame(frame);
		else paint(performance.now());
		return () => cancelAnimationFrame(raf);
	});
</script>

<div class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
	{#if kind === 'cover' && art}
		<img src={art} alt="" class="h-full w-full object-cover opacity-30" />
	{:else if scene}
		<canvas bind:this={canvas} class="h-full w-full opacity-70"></canvas>
	{/if}
</div>
