<script lang="ts">
	// The window's colour, from the playing cover: six pixels of it, stretched over everything. No filter to
	// pay for on every repaint. One long stretch leaves facets where the six pixels meet, so they are
	// doubled a few times first, which rounds them off.
	import { playback } from '$lib/player/player.svelte';
	import { getSettings } from '$lib/api';
	import { thumb } from '$lib/library/thumb';
	import { fade } from 'svelte/transition';
	import { appearance, motionMs } from '$lib/theme/theme.svelte';
	import { artworkAccent, toAccent } from '$lib/theme/artcolor';

	// The playing cover by default; the Recap passes each slide's own. `corner`: a light from the top
	// left, the way a lamp behind the stage would throw it: an ellipse of 60% of the width by 120% of
	// the height centred 10% down the left edge (fitted to samples of the reference shot), in the
	// cover's accent, strongest at the corner and gone by the far side. Painted, nothing blurs.
	// `ambient`: the rest of the window, a faint bloom of the cover's colour along the top right and the
	// bottom, so the ground is not flat. Two painted gradients; the lamp above is not touched.
	let { src = playback.now?.thumbnail, corner = false, ambient = false, flip = false }: { src?: string | null; corner?: boolean; ambient?: boolean; flip?: boolean } = $props();

	// The colours drift while music plays (`data-flow` in layout.css). Two washes turn against each other.
	const living = $derived(appearance.livingBackground);
	const still = $derived(playback.paused || !playback.now);

	let colourMs = $state(1200);
	$effect(() => {
		src;
		getSettings()
			.then((s) => (colourMs = s.crossfade === 'true' ? Math.min(10, Math.max(1, Number(s.crossfade_secs) || 5)) * 700 : 1200))
			.catch(() => {});
	});

	// The cover's colour as `--cover-light` on <html>, for the popups' own light (layout.css). Only the
	// window's light publishes it, and it leaves with it.
	// undefined until the cover has been read; null for a cover with no colour (the accent stands in).
	let hex = $state<string | null | undefined>(undefined);
	$effect(() => {
		if (!corner && !ambient) return;
		// A song with no picture (a local file) still gets the theme's own light.
		if (!src) {
			if (playback.now) hex = null;
			return;
		}
		let alive = true;
		// A cover that never finishes loading must not leave the window without its light.
		const late = setTimeout(() => alive && hex === undefined && (hex = null), 2500);
		const root = document.documentElement;
		artworkAccent(thumb(src, 120)!).then((raw) => {
			if (!alive) return;
			// Lifted to the theme's brightness: a dark cover's own colour is nearly black, and the
			// light vanished until a brighter cover came along.
			const c = raw && toAccent(raw, root.classList.contains('dark'));
			hex = c;
			if (!corner) return;
			if (c) root.style.setProperty('--cover-light', c);
			// The next launch opens in this colour (app.html).
			if (c) localStorage.setItem('splash_glow', c);
			else root.style.removeProperty('--cover-light');
		});
		// The old colour stays until the new one is read, so the two cross-fade instead of the
		// light going out between songs.
		return () => {
			alive = false;
			clearTimeout(late);
		};
	});
	$effect(() => () => {
		if (corner) document.documentElement.style.removeProperty('--cover-light');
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

{#if corner || ambient}
	<!-- Both are painted gradients of the cover's accent. A greyscale cover has none (artcolor returns
	     null): it borrows the theme's accent, a coloured light, instead of a flat grey fog. -->
	<!-- `{#if}` outside `{#key}`: a transition is local to its innermost block, and the other way
	     round the colour would swap with no fade at all. -->
	{#if hex !== undefined}
		{#key hex}
			<div
				data-cover-light
				data-flow-paused={still || undefined}
				aria-hidden="true"
				transition:fade={{ duration: motionMs(colourMs) }}
				class="pointer-events-none absolute {corner ? 'inset-y-0 left-0 w-[60%]' : 'inset-0 overflow-hidden opacity-70 dark:opacity-100'}"
			>
				<div
					data-flow={living ? 'bloom' : undefined}
					class="absolute inset-0"
					style="background:{corner
						? `radial-gradient(ellipse 100% 120% at 0% 10%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 36%, transparent) 0%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 30%, transparent) 35%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 11%, transparent) 65%, transparent 100%)`
						: `radial-gradient(60% 50% at 86% -8%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 20%, transparent), transparent 72%), radial-gradient(75% 45% at 52% 114%, color-mix(in oklab, ${hex ?? 'var(--primary)'} 15%, transparent), transparent 72%)`}"
				></div>
			</div>
		{/key}
	{/if}
{:else if src}
	<div data-cover-light data-flow-paused={still || undefined} aria-hidden="true" class="pointer-events-none absolute inset-0 overflow-hidden">
		{#key src}
			<canvas width="96" height="96" data-flow={living ? (flip ? 'flip' : 'wash') : undefined} class="absolute inset-0 size-full opacity-40 dark:opacity-70" transition:fade={{ duration: motionMs(800) }} {@attach wash(thumb(src, 96)!)}></canvas>
		{/key}
		<!-- A veil, so text keeps its contrast over a loud cover. -->
		<div class="absolute inset-0 bg-gradient-to-b from-background/45 via-background/55 to-background/70"></div>
	</div>
{/if}
