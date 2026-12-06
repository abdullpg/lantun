<script lang="ts">
	// Bars of the spectrum analyzer, from the real audio (spectrum.svelte.ts). Subscribed only while
	// someone can see them: the window shown (not in the tray, not behind the mini player), the page
	// visible, and the canvas laid out (the tabbed player hides the stage with CSS below md). Drawn
	// only when new levels arrive: no loop runs on its own.
	import { onMount } from 'svelte';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { view } from '$lib/video.svelte';

	let { class: className = '' }: { class?: string } = $props();
	let canvas: HTMLCanvasElement;
	let pageVisible = $state(false);
	let laidOut = $state(false);
	let bands: number[] = [];
	let frame = 0;

	const draw = () => {
		frame = 0;
		const ctx = canvas?.getContext('2d');
		if (!ctx) return;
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

	// WebKitGTK keeps `visibilityState` "visible" for a window hidden to the tray, so Rust's
	// ui-visible (`view.visible`) is the signal that counts. Read first so the effect always
	// depends on it (see VideoSurface.svelte).
	$effect(() => {
		const onVisibility = () =>
			(pageVisible = view.visible && document.visibilityState === 'visible');
		document.addEventListener('visibilitychange', onVisibility);
		onVisibility();
		return () => document.removeEventListener('visibilitychange', onVisibility);
	});

	onMount(() => {
		const ro = new ResizeObserver(() => (laidOut = canvas.clientWidth > 0));
		ro.observe(canvas);
		return () => {
			ro.disconnect();
			if (frame) cancelAnimationFrame(frame);
		};
	});

	$effect(() => {
		if (!pageVisible || !laidOut) return;
		const release = subscribeSpectrum(onBands);
		return () => {
			release();
			onBands([]);
		};
	});
</script>

<canvas bind:this={canvas} class="block text-primary {className}" aria-hidden="true"></canvas>
