<script lang="ts">
	// The window's colour, from the playing cover: six pixels of it, stretched over everything. No filter to
	// pay for on every repaint. One long stretch leaves facets where the six pixels meet, so they are
	// doubled a few times first, which rounds them off.
	import { playback } from '$lib/player.svelte';
	import { thumb } from '$lib/thumb';
	import { fade } from 'svelte/transition';
	import { motionMs } from '$lib/theme.svelte';
	import { artworkAccent } from '$lib/artcolor';

	// The playing cover by default; the Recap passes each slide's own. `corner`: a light from the top
	// left, the way a lamp behind the stage would throw it: an ellipse of 60% of the width by 120% of
	// the height centred 10% down the left edge (fitted to samples of the reference shot), in the
	// cover's accent, strongest at the corner and gone by the far side. Painted, nothing blurs.
	// `ambient`: the rest of the window, a faint bloom of the cover's colour along the top right and the
	// bottom, so the ground is not flat. Two painted gradients; the lamp above is not touched.
	let { src = playback.now?.thumbnail, corner = false, ambient = false }: { src?: string | null; corner?: boolean; ambient?: boolean } = $props();

	// The cover's colour as `--cover-light` on <html>, for the popups' own light (layout.css). Only the
	// window's light publishes it, and it leaves with it.
	// undefined until the cover has been read; null for a cover with no colour (the accent stands in).
	let hex = $state<string | null | undefined>(undefined);
	$effect(() => {
		if ((!corner && !ambient) || !src) return;
		let alive = true;
		const root = document.documentElement;
		artworkAccent(thumb(src, 120)!).then((c) => {
			if (!alive) return;
			hex = c;
			if (!corner) return;
			if (c) root.style.setProperty('--cover-light', c);
			else root.style.removeProperty('--cover-light');
		});
		return () => {
			alive = false;
			hex = undefined;
			if (corner) root.style.removeProperty('--cover-light');
		};
	});

	const wash = (url: string) => (canvas: HTMLCanvasElement) => {
		const img = new Image();
		img.onload = () => {
			let from: CanvasImageSource = img;
			for (let n = 6; n < canvas.width; n *= 2) {
				const step = document.createElement('canvas');
				step.width = step.height = n;
				step.getContext('2d')?.drawImage(from, 0, 0, n, n);
				from = step;
			}
			canvas.getContext('2d')?.drawImage(from, 0, 0, canvas.width, canvas.height);
		};
		img.src = url;
	};
</script>

{#if src && (corner || ambient)}
	<!-- Both are painted gradients of the cover's accent. A greyscale cover has none (artcolor returns
	     null): it borrows the theme's accent, a coloured light, instead of a flat grey fog. -->
	{#key hex}
		{#if hex !== undefined}
			<div
				data-cover-light
				aria-hidden="true"
				transition:fade={{ duration: motionMs(900) }}
				class="pointer-events-none absolute {corner ? 'inset-y-0 left-0 w-[60%]' : 'inset-0 opacity-70 dark:opacity-100'}"
				style="background:{corner
					? `radial-gradient(ellipse 100% 120% at 0% 10%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 36%, transparent) 0%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 30%, transparent) 35%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 11%, transparent) 65%, transparent 100%)`
					: `radial-gradient(60% 50% at 86% -8%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 20%, transparent), transparent 72%), radial-gradient(75% 45% at 52% 114%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 15%, transparent), transparent 72%)`}"
			></div>
		{/if}
	{/key}
{:else if src}
	<div data-cover-light aria-hidden="true" class="pointer-events-none absolute inset-0">
		{#key src}
			<canvas width="96" height="96" class="absolute inset-0 size-full opacity-40 dark:opacity-70" transition:fade={{ duration: motionMs(800) }} {@attach wash(thumb(src, 96)!)}></canvas>
		{/key}
		<!-- A veil, so text keeps its contrast over a loud cover. -->
		<div class="absolute inset-0 bg-gradient-to-b from-background/20 via-background/35 to-background/60"></div>
	</div>
{/if}
