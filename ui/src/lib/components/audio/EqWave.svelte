<script lang="ts">
	// The sound as a moving wave with the equalizer's response drawn over it, both from 20 Hz to
	// 20 kHz. The wave is written straight to the path: no re-render 30 times a second.
	import { curve, logFreqs, type EqState } from '$lib/eq-curve';
	import { subscribeSpectrum, viz } from '$lib/spectrum.svelte';
	import { bandLevel, follower } from '$lib/viz';
	import { view } from '$lib/video.svelte';
	import { scrolling } from '$lib/scrolling';
	import { motionMs } from '$lib/theme.svelte';
	import { np } from '$lib/player.svelte';

	let { eq }: { eq: EqState } = $props();

	const POINTS = 64;
	const edges = logFreqs(POINTS + 1);
	const follow = follower(() => viz, () => motionMs(1) === 0);

	const response = $derived(
		curve({ ...eq, on: true }, 48000, 161)
			.db.map((db, i) => `${i ? 'L' : 'M'}${((i / 160) * 100).toFixed(2)} ${(50 - Math.min(24, Math.max(-24, db)) * 2).toFixed(2)}`)
			.join('')
	);

	// A closed area through the midpoints, so neighbouring bands flow into each other.
	function area(heights: number[]) {
		const x = (i: number) => ((i + 0.5) / heights.length) * 100;
		const y = (i: number) => 100 - heights[i] * 100;
		let d = `M0 100L0 ${y(0).toFixed(1)}`;
		for (let i = 0; i < heights.length - 1; i++) {
			d += `Q${x(i).toFixed(2)} ${y(i).toFixed(1)} ${((x(i) + x(i + 1)) / 2).toFixed(2)} ${((y(i) + y(i + 1)) / 2).toFixed(1)}`;
		}
		return `${d}L100 ${y(heights.length - 1).toFixed(1)}L100 100Z`;
	}

	let wave: SVGPathElement | undefined = $state();
	let pageVisible = $state(document.visibilityState === 'visible');
	$effect(() => {
		if (!pageVisible || !view.visible || np.open) return;
		const release = subscribeSpectrum((db) => {
			const heights = follow(Array.from({ length: POINTS }, (_, i) => bandLevel(db, edges[i], edges[i + 1])));
			if (scrolling() && db.some((v) => v > -90)) return;
			wave?.setAttribute('d', area(heights));
		});
		return () => {
			release();
			wave?.setAttribute('d', '');
		};
	});
</script>

<svelte:document onvisibilitychange={() => (pageVisible = document.visibilityState === 'visible')} />

<svg viewBox="0 0 100 100" preserveAspectRatio="none" class="h-24 w-full rounded-xl border bg-card text-primary" aria-hidden="true">
	<path d="M0 50H100" class="stroke-foreground/20" stroke-dasharray="4 4" fill="none" vector-effect="non-scaling-stroke" />
	<path bind:this={wave} class="fill-primary/30" />
	<path d={response} fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
</svg>
