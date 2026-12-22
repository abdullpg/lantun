<script lang="ts">
	import { appearance, motionMs, theme } from '$lib/theme.svelte';
	import { FRAME } from '$lib/ballistics';
	import { view } from '$lib/video.svelte';

	let {
		pct,
		paused,
		duration = 0,
		dragging = false,
		strokeWidth = 3.5,
		thumbWidth = 4,
		thumbHeight = 18,
		maxAmp = 2.8,
		wavelength = 20
	}: {
		pct: number;
		paused: boolean;
		duration?: number;
		dragging?: boolean;
		strokeWidth?: number;
		thumbWidth?: number;
		thumbHeight?: number;
		maxAmp?: number;
		wavelength?: number;
	} = $props();

	// Material keeps its bar handle and gap. Elsewhere the line is one iOS capsule: no handle, and the
	// wave lies flat while it is being dragged.
	const ios = $derived(theme.id !== 'material');
	const thickness = $derived(ios ? strokeWidth + 1.5 : strokeWidth);

	let svgEl: SVGSVGElement | undefined = $state();
	let pathEl: SVGPathElement | undefined = $state();
	let unplayedEl: SVGLineElement | undefined = $state();
	let thumbEl: SVGLineElement | undefined = $state();
	let seekW = 0;
	let seekH = 16;
	let wavePhase = 0;
	let waveAmp = 0;
	let curPct = 0;
	let displayPct = 0;
	let curPlaying = false;
	let curDuration = 0;
	let curDragging = false;
	let kickWave: () => void = () => {};

	function updateSvg(width: number, height: number, progress: number, phase: number, amp: number) {
		if (!pathEl || !unplayedEl || !thumbEl) return;
		const cy = (height || 16) / 2;
		const r = thickness / 2;
		const x0 = Math.ceil(r);
		const clamped = Math.min(1, Math.max(0, progress));
		const thumbX = x0 + clamped * Math.max(0, width - x0 * 2);
		const gap = ios ? 0 : thickness + thumbWidth / 2 + 2;

		const thHalf = thumbHeight / 2;
		const tx = thumbX.toFixed(2);
		thumbEl.setAttribute('x1', tx);
		thumbEl.setAttribute('x2', tx);
		thumbEl.setAttribute('y1', (cy - thHalf).toFixed(2));
		thumbEl.setAttribute('y2', (cy + thHalf).toFixed(2));

		const ux1 = thumbX + gap;
		const ux2 = width - x0;
		if (ux2 > ux1 + 0.5) {
			unplayedEl.setAttribute('x1', ux1.toFixed(2));
			unplayedEl.setAttribute('x2', ux2.toFixed(2));
			unplayedEl.setAttribute('y1', cy.toFixed(2));
			unplayedEl.setAttribute('y2', cy.toFixed(2));
			unplayedEl.setAttribute('visibility', 'visible');
		} else {
			unplayedEl.setAttribute('visibility', 'hidden');
		}

		const x1 = thumbX - gap;
		if (x1 <= x0 + 0.5) {
			pathEl.setAttribute('d', '');
			return;
		}
		const a = amp * amp * (3 - 2 * amp);
		if (a < 0.002) {
			pathEl.setAttribute('d', `M ${x0} ${cy} L ${x1.toFixed(2)} ${cy}`);
			return;
		}
		const len = x1 - x0;
		const peak = maxAmp * a;
		const taper = Math.min(10, len * 0.4);
		const step = 2;
		let d = `M ${x0} ${cy}`;
		for (let x = x0 + step; x < x1; x += step) {
			const edge = Math.min(x - x0, x1 - x);
			const env = taper > 0 && edge < taper ? 0.5 * (1 - Math.cos(Math.PI * (edge / taper))) : 1;
			const y = cy + env * peak * Math.sin(((x - x0) / wavelength) * Math.PI * 2 - phase);
			d += ` L ${x.toFixed(1)} ${y.toFixed(2)}`;
		}
		d += ` L ${x1.toFixed(2)} ${cy}`;
		pathEl.setAttribute('d', d);
	}

	$effect(() => {
		const nextPct = pct;
		curPlaying = !paused;
		curDuration = duration;
		curDragging = dragging;
		if (dragging || paused || Math.abs(nextPct - displayPct) > 0.025) {
			displayPct = nextPct;
		}
		curPct = nextPct;
		kickWave();
	});

	// Steady waving draws at an even 30 fps, not every display frame: each draw rebuilds the path and
	// repaints the bar, and at 60 Hz the wave travels 0.3 px a frame, so the extra draws bought
	// nothing visible. Growing, flattening and dragging still draw every frame. (24 fps on a 60 Hz
	// screen alternated 2 and 3 frames apart, which read as judder.)
	$effect(() => {
		// Read first so the effect depends on it: nothing runs for a window hidden to the tray.
		if (!view.visible || !svgEl || !pathEl) return;
		const svg = svgEl;
		let raf = 0;
		let lastT = 0;

		const render = () => {
			updateSvg(seekW, seekH, displayPct, wavePhase, waveAmp);
		};

		// Playing or still settling, and laid out somewhere to be seen.
		const moving = () => (curPlaying || waveAmp > 0) && seekW > 0;

		const tick = (now: number) => {
			raf = 0;
			// Flat with Motion off (or the OS's reduced motion): only the progress moves.
			const target = curPlaying && !(ios && curDragging) && motionMs(1000) ? 1 : 0;
			if (!appearance.smoothFrames && waveAmp === target && !curDragging && lastT && now - lastT < FRAME) {
				raf = requestAnimationFrame(tick);
				return;
			}
			const dt = lastT ? Math.min(64, Math.max(0, now - lastT)) : 16;
			lastT = now;
			if (waveAmp < target) {
				waveAmp = Math.min(1, waveAmp + dt / 280);
			} else if (waveAmp > target) {
				waveAmp = Math.max(0, waveAmp - dt / 280);
			}
			if (curPlaying && !curDragging) {
				if (curDuration > 0) {
					displayPct = Math.min(1, displayPct + dt / (curDuration * 1000));
				}
				displayPct += (curPct - displayPct) * Math.min(1, dt / 180);
			} else {
				displayPct = curPct;
			}
			if (waveAmp > 0) {
				wavePhase = (wavePhase + (dt / 1100) * Math.PI * 2) % (Math.PI * 2);
			}
			render(); // keeps moving while the page scrolls: a frozen wave read as the player hanging
			if (moving()) raf = requestAnimationFrame(tick);
			else lastT = 0;
		};

		kickWave = () => {
			// A running loop picks the change up on its next draw.
			if (raf) return;
			render();
			if (moving()) {
				lastT = performance.now();
				raf = requestAnimationFrame(tick);
			}
		};

		const ro = new ResizeObserver((entries) => {
			const rect = entries[0]?.contentRect;
			const w = rect?.width ?? 0;
			const h = rect?.height || 16;
			if (w !== seekW || h !== seekH) {
				seekW = w;
				seekH = h;
				kickWave();
			}
		});
		ro.observe(svg);
		kickWave();

		return () => {
			ro.disconnect();
			cancelAnimationFrame(raf);
			kickWave = () => {};
		};
	});
</script>

	<svg
		bind:this={svgEl}
		class="m3-seek-svg pointer-events-none absolute inset-0 h-full w-full overflow-visible"
		aria-hidden="true"
	>
		<line
			bind:this={unplayedEl}
			class="m3-seek-unplayed"
			stroke="var(--secondary)"
			stroke-width={thickness}
			stroke-linecap="round"
			visibility="hidden"
		/>
		<path
			bind:this={pathEl}
			fill="none"
			stroke="var(--primary)"
			stroke-width={thickness}
			stroke-linecap="round"
			stroke-linejoin="round"
		/>
		<line
			bind:this={thumbEl}
			class="m3-seek-thumb"
			stroke="var(--primary)"
			stroke-width={thumbWidth}
			stroke-linecap="round"
		/>
	</svg>
