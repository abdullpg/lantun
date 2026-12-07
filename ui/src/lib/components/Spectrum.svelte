<script lang="ts">
	// The spectrum analyzer (a filled area, or the radial visualizer), from the real audio (spectrum.svelte.ts). Subscribed only while
	// someone can see them: the window shown (not in the tray, not behind the mini player), the page
	// visible, and the canvas laid out (the tabbed player hides the stage with CSS below md). New
	// levels are targets: the levels chase them (ballistics.ts) at an even 30 fps, which also fills in
	// between updates that arrive unevenly, and the loop ends once they get there.
	import { onMount } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { subscribeSpectrum } from '$lib/spectrum.svelte';
	import { view } from '$lib/video.svelte';
	import { scrolling } from '$lib/scrolling';
	import { FRAME, follow } from '$lib/ballistics';
	import { appearance } from '$lib/theme.svelte';

	// `radial`: the visualizer, a ring of spokes with a pulse that follows the bass. Standing still
	// under prefers-reduced-motion, and with Motion off.
	let { class: className = '', radial = false }: { class?: string; radial?: boolean } = $props();
	const still = new MediaQuery('(prefers-reduced-motion: reduce)');
	let canvas: HTMLCanvasElement;
	let pageVisible = $state(false);
	let laidOut = $state(false);
	// 31 heights, 0..1: what is drawn, and where it is heading.
	let bands: number[] = [];
	let target: number[] = [];
	// The canvas' CSS size, from the ResizeObserver: reading it per frame forces a layout.
	let cssW = 0;
	let cssH = 0;
	// A 32 dB window from -57 dBFS, tilted 0.8 dB per third-octave (2.4 dB/oct) around 1.25 kHz,
	// since music carries less energy the higher the band.
	const level = (db: number, i: number) => Math.min(1, Math.max(0, (db + 0.8 * (i - 18) + 57) / 32));
	// Neighbours merged by their loudest, for drawings too small for 31 marks.
	const grouped = (size: number) =>
		Array.from({ length: Math.ceil(bands.length / size) }, (_, i) => Math.max(...bands.slice(i * size, (i + 1) * size)));
	// Read from the canvas when it mounts, resizes or is subscribed again, not per frame.
	let color = '';
	const readColor = () => (color = getComputedStyle(canvas).color);
	let frame = 0;
	let drawnAt = 0;

	const draw = () => {
		const ctx = canvas?.getContext('2d');
		if (!ctx) return;
		const dpr = window.devicePixelRatio || 1;
		const w = Math.round(cssW * dpr);
		const h = Math.round(cssH * dpr);
		if (canvas.width !== w || canvas.height !== h) {
			canvas.width = w;
			canvas.height = h;
		}
		ctx.clearRect(0, 0, w, h);
		if (bands.length === 0 || (radial && (still.current || appearance.motion === 'off'))) return;
		// `text-primary` on the canvas: the drawing follows the theme's accent.
		ctx.fillStyle = ctx.strokeStyle = color || readColor();
		if (radial) {
			const cx = w / 2;
			const cy = h / 2;
			const r0 = Math.min(w, h) * 0.22;
			const reach = Math.min(w, h) * 0.26;
			// Bass (50 to 160 Hz) swells the ring and a soft disc inside it.
			const bass = bands.slice(4, 10).reduce((a, b) => a + b, 0) / 6;
			ctx.globalAlpha = 0.18 + bass * 0.3;
			ctx.beginPath();
			ctx.arc(cx, cy, r0 * (0.7 + bass * 0.25), 0, Math.PI * 2);
			ctx.fill();
			ctx.globalAlpha = 1;
			ctx.lineWidth = Math.max(2, 3 * dpr);
			ctx.lineCap = 'round';
			// Mirrored: low bands at the bottom, rising up both sides.
			const spokes = grouped(2);
			const n = spokes.length * 2;
			ctx.beginPath();
			for (let i = 0; i < n; i++) {
				const v = spokes[i < spokes.length ? i : n - 1 - i];
				const a = Math.PI / 2 + ((i + 0.5) / n) * Math.PI * 2;
				const r1 = r0 + Math.max(dpr * 2, v * reach);
				ctx.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0);
				ctx.lineTo(cx + Math.cos(a) * r1, cy + Math.sin(a) * r1);
			}
			ctx.stroke();
			return;
		}
		// The default look: one filled area under a smooth curve through the 31 bands. Quadratics
		// between midpoints, which never swing past the levels they join.
		const x = (i: number) => (i * w) / (bands.length - 1);
		const y = (i: number) => h - Math.max(dpr, bands[i] * h);
		ctx.globalAlpha = 0.85;
		ctx.beginPath();
		ctx.moveTo(0, h);
		ctx.lineTo(0, y(0));
		for (let i = 1; i < bands.length; i++)
			ctx.quadraticCurveTo(x(i - 1), y(i - 1), (x(i - 1) + x(i)) / 2, (y(i - 1) + y(i)) / 2);
		ctx.lineTo(w, y(bands.length - 1));
		ctx.lineTo(w, h);
		ctx.fill();
		ctx.globalAlpha = 1;
	};
	const tick = (now: number) => {
		frame = 0;
		// Not while the reader scrolls: the levels are kept, the next update after it resumes.
		if (scrolling()) return;
		if (now - drawnAt >= FRAME) {
			// Capped, so the first frame after a rest moves one step instead of jumping there.
			const dt = Math.min(50, now - drawnAt);
			drawnAt = now;
			bands = target.map((t, i) => follow(bands[i] ?? 0, t, dt));
			draw();
			// Close enough to be the same pixel: nothing left to move until the next levels.
			if (bands.every((v, i) => Math.abs(v - target[i]) < 0.004)) return;
		}
		frame = requestAnimationFrame(tick);
	};
	const onBands = (db: number[]) => {
		target = db.map(level);
		if (!db.length) {
			// Unsubscribed: clear at once and stop.
			cancelAnimationFrame(frame);
			frame = 0;
			bands = [];
			draw();
		} else if (!frame && !scrolling() && target.some((t, i) => Math.abs((bands[i] ?? 0) - t) >= 0.004))
			// Silence on a pause repeats the same levels: nothing to move, so nothing starts.
			frame = requestAnimationFrame(tick);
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
			cssW = canvas.clientWidth;
			cssH = canvas.clientHeight;
			laidOut = cssW > 0;
			readColor();
			draw(); // a resize clears the canvas, and the loop may be at rest
		});
		ro.observe(canvas);
		return () => {
			ro.disconnect();
			cancelAnimationFrame(frame);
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
