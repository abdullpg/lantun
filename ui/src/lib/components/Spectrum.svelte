<script lang="ts">
	// Bars of the spectrum analyzer, from the real audio (spectrum.svelte.ts). Subscribed only while
	// someone can see them: the window shown (not in the tray, not behind the mini player), the page
	// visible, and the canvas laid out (the tabbed player hides the stage with CSS below md). Drawn
	// only when new levels arrive: no loop runs on its own.
	import { onMount } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { view } from '$lib/video.svelte';
	import { scrolling } from '$lib/scrolling';

	// `radial`: the visualizer, a ring of spokes with a pulse that follows the bass. Standing still
	// under prefers-reduced-motion.
	let { class: className = '', radial = false }: { class?: string; radial?: boolean } = $props();
	const still = new MediaQuery('(prefers-reduced-motion: reduce)');
	let canvas: HTMLCanvasElement;
	let pageVisible = $state(false);
	let laidOut = $state(false);
	let bands: number[] = [];
	// Read from the canvas when it mounts, resizes or is subscribed again, not per frame.
	let color = '';
	const readColor = () => (color = getComputedStyle(canvas).color);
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
		if (bands.length === 0 || (radial && still.current)) return;
		// `text-primary` on the canvas: the bars follow the theme's accent.
		ctx.fillStyle = ctx.strokeStyle = color || readColor();
		if (radial) {
			const cx = w / 2;
			const cy = h / 2;
			const r0 = Math.min(w, h) * 0.22;
			const reach = Math.min(w, h) * 0.26;
			// Bass (the lowest three bands) swells the ring and a soft disc inside it.
			const bass = (bands[0] + (bands[1] ?? 0) + (bands[2] ?? 0)) / 3;
			ctx.globalAlpha = 0.18 + bass * 0.3;
			ctx.beginPath();
			ctx.arc(cx, cy, r0 * (0.6 + bass * 0.5), 0, Math.PI * 2);
			ctx.fill();
			ctx.globalAlpha = 1;
			ctx.lineWidth = Math.max(2, 3 * dpr);
			ctx.lineCap = 'round';
			// Mirrored: low bands at the bottom, rising up both sides.
			const n = bands.length * 2;
			ctx.beginPath();
			for (let i = 0; i < n; i++) {
				const v = bands[i < bands.length ? i : n - 1 - i];
				const a = Math.PI / 2 + ((i + 0.5) / n) * Math.PI * 2;
				const r1 = r0 + Math.max(dpr * 2, v * reach);
				ctx.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0);
				ctx.lineTo(cx + Math.cos(a) * r1, cy + Math.sin(a) * r1);
			}
			ctx.stroke();
			return;
		}
		const gap = Math.max(1, Math.round(2 * dpr));
		const bar = (w - gap * (bands.length - 1)) / bands.length;
		bands.forEach((v, i) => {
			const bh = Math.max(dpr, v * h);
			ctx.fillRect(i * (bar + gap), h - bh, bar, bh);
		});
	};
	const onBands = (b: number[]) => {
		// Radial: a fall of at most 18% per update, so the spokes ease down instead of flickering.
		bands = radial && b.length ? b.map((v, i) => Math.max(v, (bands[i] ?? 0) * 0.82)) : b;
		// Not while something scrolls: the levels are kept, the next update after it draws them.
		if (!frame && !(bands.length && scrolling())) frame = requestAnimationFrame(draw);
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
		const ro = new ResizeObserver(() => {
			laidOut = canvas.clientWidth > 0;
			readColor();
		});
		ro.observe(canvas);
		return () => {
			ro.disconnect();
			if (frame) cancelAnimationFrame(frame);
		};
	});

	$effect(() => {
		if (!pageVisible || !laidOut) return;
		readColor();
		const release = subscribeSpectrum(onBands);
		return () => {
			release();
			onBands([]);
		};
	});
</script>

<canvas bind:this={canvas} class="block text-primary {className}" aria-hidden="true"></canvas>
