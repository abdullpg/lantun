<script lang="ts">
	// Bars of the spectrum analyzer, from the real audio (spectrum.svelte.ts). Subscribed only while
	// mounted and while the page is visible, and drawn only when new levels arrive: no loop runs
	// on its own.
	import { onMount } from 'svelte';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';

	let { class: className = '' }: { class?: string } = $props();
	let canvas: HTMLCanvasElement;

	onMount(() => {
		const ctx = canvas.getContext('2d');
		if (!ctx) return;
		let bands: number[] = [];
		let frame = 0;
		let release: (() => void) | null = null;

		const draw = () => {
			frame = 0;
			const dpr = window.devicePixelRatio || 1;
			const w = Math.round(canvas.clientWidth * dpr);
			const h = Math.round(canvas.clientHeight * dpr);
			if (canvas.width !== w || canvas.height !== h) {
				canvas.width = w;
				canvas.height = h;
			}
			ctx.clearRect(0, 0, w, h);
			if (bands.length === 0) return;
			// `text-primary` on the canvas: the bars follow the theme's accent.
			ctx.fillStyle = getComputedStyle(canvas).color;
			const gap = Math.max(1, Math.round(2 * dpr));
			const bar = (w - gap * (bands.length - 1)) / bands.length;
			bands.forEach((v, i) => {
				const bh = Math.max(dpr, v * h);
				ctx.fillRect(i * (bar + gap), h - bh, bar, bh);
			});
		};
		const onBands = (b: number[]) => {
			bands = b;
			if (!frame) frame = requestAnimationFrame(draw);
		};
		const sync = () => {
			const visible = document.visibilityState === 'visible';
			if (visible && !release) {
				release = subscribeSpectrum(onBands);
			} else if (!visible && release) {
				release();
				release = null;
				onBands([]);
			}
		};
		sync();
		document.addEventListener('visibilitychange', sync);
		return () => {
			document.removeEventListener('visibilitychange', sync);
			release?.();
			if (frame) cancelAnimationFrame(frame);
		};
	});
</script>

<canvas bind:this={canvas} class="block text-primary {className}" aria-hidden="true"></canvas>
