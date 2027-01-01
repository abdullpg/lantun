<script lang="ts">
	import { appearance, motionMs, theme } from '$lib/theme/theme.svelte';
	import { FRAME } from '$lib/audio/ballistics';
	import { view } from '$lib/system/video.svelte';
	import { heightAt, newWater, poke, still, stepWater, type Water } from '$lib/rain/waterline';
	import { frameAfter } from '$lib/motion/pace';
	import { AMP, travel } from '$lib/motion/seekwave';
	import { playback } from '$lib/player/player.svelte';
	import { seekMarks } from '$lib/lyrics/seekmarks.svelte';

	let {
		pct,
		paused,
		duration = 0,
		dragging = false,
		strokeWidth = 3.5,
		thumbWidth = 4,
		thumbHeight = 18,
		maxAmp = AMP
	}: {
		pct: number;
		paused: boolean;
		duration?: number;
		dragging?: boolean;
		strokeWidth?: number;
		thumbWidth?: number;
		thumbHeight?: number;
		maxAmp?: number;
	} = $props();

	// Material keeps its bar handle and gap. Elsewhere the line is one iOS capsule: no handle, and the
	// wave lies flat while it is being dragged.
	const ios = $derived(theme.id !== 'material');
	const thickness = $derived(ios ? strokeWidth + 1.5 : strokeWidth);

	// The chorus (or most replayed part) is painted into the line itself: one colour while it is
	// ahead, another once the wave has run over it.
	const uid = $props.id();
	const marks = $derived(seekMarks());
	const REST = 'var(--seek-rest, var(--secondary))';
	const SUNG = 'oklch(from var(--primary) 0.82 0.16 calc(h + 70))';
	const AHEAD = `color-mix(in oklab, ${SUNG} 60%, ${REST})`;
	/** The marked stretches as shares of the line. */
	const parts = $derived(
		playback.duration > 0
			? marks.paint.map(([from, to]) => [from, to].map((ms) => Math.min(1, Math.max(0, ms / (playback.duration * 1000)))))
			: []
	);
	/** Hard-edged stops: `base` all along, `mark` over the marked stretches. */
	const stops = (base: string, mark: string) => [
		[0, base],
		...parts.flatMap(([from, to]) => [[from, base], [from, mark], [to, mark], [to, base]]),
		[1, base]
	] as [number, string][];

	let svgEl: SVGSVGElement | undefined = $state();
	let pathEl: SVGPathElement | undefined = $state();
	let unplayedEl: SVGPathElement | undefined = $state();
	let thumbEl: SVGLineElement | undefined = $state();
	let seekW = 0;
	let seekH = 16;
	/** Seconds the wave has been running. */
	let waveTime = 0;
	let waveAmp = 0;
	let curPct = 0;
	let displayPct = 0;
	// The head after a jump (next song, a seek): pulled to its new place on a spring, not teleported.
	let pulling = false;
	let headV = 0;
	let placed = false;
	let curPlaying = false;
	let curDuration = 0;
	let curDragging = false;
	let kickWave: () => void = () => {};
	// The played part carries running water waves (`seekwave.ts`). On top of it the whole line is water
	// (`waterline.ts`), which rain and the pointer ripple.
	let water: Water = newWater(1);

	/** What was last drawn, for `lift`. */
	const drawn = { x0: 0, x1: 0, end: 0, a: 0 };
	/** How far the line stands above its flat self at `x`: what rain lands and rolls on. */
	function lift(x: number): number {
		const { x0, x1, end, a } = drawn;
		const played = x <= x1;
		const pin = Math.min(1, Math.max(0, Math.min(x - x0, end - x) / 10));
		const ripple = Math.max(-4.5, Math.min(4.5, heightAt(water, x))) * pin * (played ? 0.55 - 0.25 * a : 0.45);
		return ripple + (played && a ? maxAmp * a * travel(x, waveTime, x0, x1) : 0);
	}

	/** Where the playhead sits along the line. */
	function headAt(width: number, progress: number) {
		const x0 = Math.ceil(thickness / 2);
		return x0 + Math.min(1, Math.max(0, progress)) * Math.max(0, width - x0 * 2);
	}
	function advance(dt: number) {
		if (waveAmp > 0) waveTime += dt;
		stepWater(water, dt);
	}
	/** The line from `from` to `to`, pinned where it starts and ends. `tall` is the height of the
	 *  wave on it, none for what is still to be played. */
	function surface(from: number, to: number, cy: number, x0: number, end: number, scale: number, tall = 0) {
		let d = '';
		for (let x = from; ; x = Math.min(to, x + 2)) {
			const pin = Math.min(1, Math.max(0, Math.min(x - x0, end - x) / 10));
			const ripple = Math.max(-4.5, Math.min(4.5, heightAt(water, x))) * pin * scale;
			const y = cy - ripple - (tall ? tall * travel(x, waveTime, from, to) : 0);
			d += `${d ? ' L' : 'M'} ${x.toFixed(1)} ${y.toFixed(2)}`;
			if (x >= to) return d;
		}
	}

	function updateSvg(width: number, height: number, progress: number) {
		if (!pathEl || !unplayedEl || !thumbEl) return;
		const cy = (height || 16) / 2;
		const r = thickness / 2;
		const x0 = Math.ceil(r);
		const thumbX = headAt(width, progress);
		const gap = ios ? 0 : thickness + thumbWidth / 2 + 2;

		const thHalf = thumbHeight / 2;
		const tx = thumbX.toFixed(2);
		thumbEl.setAttribute('x1', tx);
		thumbEl.setAttribute('x2', tx);
		thumbEl.setAttribute('y1', (cy - thHalf).toFixed(2));
		thumbEl.setAttribute('y2', (cy + thHalf).toFixed(2));

		const ux1 = thumbX + gap;
		const ux2 = width - x0;
		unplayedEl.setAttribute('d', ux2 > ux1 + 0.5 ? surface(ux1, ux2, cy, x0, ux2, 0.45) : '');
		const x1 = thumbX - gap;
		const a = waveAmp * waveAmp * (3 - 2 * waveAmp);
		pathEl.setAttribute('d', x1 > x0 + 0.5 ? surface(x0, x1, cy, x0, ux2, 0.55 - 0.25 * a, maxAmp * a) : '');
		Object.assign(drawn, { x0, x1, end: ux2, a });
	}

	$effect(() => {
		const nextPct = pct;
		curPlaying = !paused;
		curDuration = duration;
		curDragging = dragging;
		if (dragging || !placed) {
			[displayPct, pulling, headV] = [nextPct, false, 0];
		} else if (!pulling && Math.abs(nextPct - displayPct) > 0.025 && motionMs(1000)) {
			pulling = true;
			// The water where the head lets go is left rocking.
			poke(water, headAt(seekW, displayPct), 30);
		} else if (!pulling && (paused || Math.abs(nextPct - displayPct) > 0.025)) {
			displayPct = nextPct;
		}
		placed = true;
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
		Object.assign(svg, { lift });
		let pending: (() => void) | null = null;
		let lastT = 0;

		const render = () => {
			updateSvg(seekW, seekH, displayPct);
		};

		// Playing or water still moving, and laid out somewhere to be seen.
		const moving = () => (curPlaying || pulling || waveAmp > 0 || !still(water)) && seekW > 0;

		const tick = (now: number) => {
			pending = null;
			// Flat with Motion off (or the OS's reduced motion): only the progress moves.
			// A line under tension ripples less: the wave sinks while the head is pulled, then returns.
			const target = curPlaying && !(ios && curDragging) && motionMs(1000) ? (pulling ? 0.3 : 1) : 0;
			const dt = lastT ? Math.min(64, Math.max(0, now - lastT)) : 16;
			lastT = now;
			if (waveAmp < target) {
				waveAmp = Math.min(1, waveAmp + dt / 280);
			} else if (waveAmp > target) {
				waveAmp = Math.max(0, waveAmp - dt / 280);
			}
			if (pulling) {
				for (let left = dt / 1000; left > 0; left -= 1 / 120) {
					const h = Math.min(left, 1 / 120);
					headV += (170 * (curPct - displayPct) - 20 * headV) * h;
					displayPct += headV * h;
				}
				if (Math.abs(curPct - displayPct) < 0.002 && Math.abs(headV) < 0.02)
					[displayPct, pulling, headV] = [curPct, false, 0];
			} else if (curPlaying && !curDragging) {
				if (curDuration > 0) {
					displayPct = Math.min(1, displayPct + dt / (curDuration * 1000));
				}
				displayPct += (curPct - displayPct) * Math.min(1, dt / 180);
			} else {
				displayPct = curPct;
			}
			// Motion off: the line stays flat.
			if (motionMs(1000)) advance(dt / 1000);
			else (water.u.fill(0), water.v.fill(0));
			render(); // keeps moving while the page scrolls: a frozen wave read as the player hanging
			// Steady waving sleeps between draws; growing, flattening and dragging take every frame.
			const steady = !appearance.smoothFrames && waveAmp === target && !curDragging && !pulling;
			if (moving()) pending = frameAfter(steady ? FRAME : 0, tick);
			else lastT = 0;
		};

		kickWave = () => {
			// A running loop picks the change up on its next draw.
			if (pending) return;
			render();
			if (moving()) {
				lastT = performance.now();
				pending = frameAfter(0, tick);
			}
		};

		const ro = new ResizeObserver((entries) => {
			const rect = entries[0]?.contentRect;
			const w = rect?.width ?? 0;
			const h = rect?.height || 16;
			if (w !== seekW || h !== seekH) {
				const wider = w !== seekW;
				seekW = w;
				seekH = h;
				if (wider) {
					water = newWater(w, { c: 90, damping: 1.4, beach: 8, viscosity: 12 });
					// Already under way, not a flat line that starts to rise.
					if (curPlaying && motionMs(1000)) waveAmp = 1;
				}
				kickWave();
			}
		});
		ro.observe(svg);
		kickWave();

		// Rain landing on the line (RainGlass.svelte) and the pointer brushing it ripple it.
		const host = svg.parentElement!;
		const touch = (clientX: number, push: number) => {
			if (!motionMs(1000)) return;
			poke(water, clientX - svg.getBoundingClientRect().left, push);
			kickWave();
		};
		const drop = (e: Event) => {
			const { clientX, r } = (e as CustomEvent<{ clientX: number; r: number }>).detail;
			touch(clientX, -8 - r * 5);
		};
		const brush = (e: PointerEvent) => touch(e.clientX, -Math.min(22, Math.abs(e.movementX) * 1.6 + 3));
		host.addEventListener('water-drop', drop);
		host.addEventListener('pointermove', brush);

		return () => {
			ro.disconnect();
			host.removeEventListener('water-drop', drop);
			host.removeEventListener('pointermove', brush);
			pending?.();
			kickWave = () => {};
		};
	});
</script>

	<svg
		bind:this={svgEl}
		class="m3-seek-svg pointer-events-none absolute inset-0 h-full w-full overflow-visible"
		aria-hidden="true"
	>
		{#if parts.length}
			{#each [['played', 'var(--primary)', SUNG], ['rest', REST, AHEAD]] as [name, base, mark] (name)}
				<linearGradient id="{uid}-{name}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="100%" y2="0">
					{#each stops(base, mark) as [at, colour], i (i)}
						<stop offset={at} style="stop-color:{colour}" />
					{/each}
				</linearGradient>
			{/each}
		{/if}
		<path
			bind:this={unplayedEl}
			class="m3-seek-unplayed"
			fill="none"
			stroke={parts.length ? `url(#${uid}-rest)` : REST}
			stroke-width={thickness}
			stroke-linecap="round"
			stroke-linejoin="round"
		/>
		<path
			bind:this={pathEl}
			fill="none"
			stroke={parts.length ? `url(#${uid}-played)` : 'var(--primary)'}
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
