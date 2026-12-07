<script lang="ts">
	// Theater's living backdrop. The wash is the bitmap `artroom.svelte.ts` blurred once per track;
	// here it is only moved: two layers a quarter of the window each, scaled up, drifting on long CSS
	// keyframes. `steps()` holds them to 24 changes a second, so the compositor has nothing to redo on
	// the other vsyncs. No filter, no JS clock; transform and opacity only.
	import { fade } from 'svelte/transition';
	import { motionMs } from '$lib/theme.svelte';
	import { tapSpectrum } from '$lib/spectrum.svelte';

	let {
		wash,
		washVars,
		mesh,
		glow,
		live,
		boost
	}: {
		wash: string | null;
		washVars: string;
		mesh: string;
		glow: string;
		/** False while nobody can see it or the song is paused: everything stops where it is. */
		live: boolean;
		/** F1: the room comes up once. */
		boost: boolean;
	} = $props();

	// The bass light. A tap, not a subscription: it shows only when something else already has the
	// spectrum filter on, and never turns it on itself.
	let bass: HTMLElement;
	$effect(() => {
		if (!live || !motionMs(1)) return;
		const el = bass;
		let level = 0;
		const stop = tapSpectrum((db) => {
			// 50 to 160 Hz, -45..-12 dBFS.
			const now = db.length ? db.slice(4, 10).reduce((a, b) => a + b, 0) / 6 : -90;
			const v = Math.min(1, Math.max(0, (now + 45) / 33));
			level += (v - level) * (v > level ? 0.5 : 0.15);
			el.style.opacity = (level * 0.22).toFixed(3);
		});
		return () => {
			stop();
			el.style.opacity = '0';
		};
	});
</script>

<div
	class="pointer-events-none absolute inset-0"
	data-live={live || undefined}
	data-boost={boost || undefined}
>
	{#if wash}
		{#key wash}
			<!-- A new track's wash crossfades with the last one's. -->
			<div transition:fade={{ duration: motionMs(700) }} class="absolute inset-0" style={washVars}>
				<div class="drift a" style="background-image:url({wash})"></div>
				<div class="drift b" style="background-image:url({wash})"></div>
			</div>
		{/key}
	{/if}
	<!-- The room light: soft blobs off the cover's own colour. Painted fills, and still. -->
	<div class="absolute -inset-[15%]" style="background-image:{mesh}"></div>
	<div class="lift absolute inset-0" style="background-image:{mesh}"></div>
	<div bind:this={bass} class="absolute inset-0 opacity-0" style="background-image:{glow}"></div>
</div>

<style>
	/* F1's lift is a second coat of the room light fading in. Don't scale this room instead: scaling
	   the box that holds the moving layers cost two frames in three on F1 (measured). */
	.lift {
		opacity: 0;
		will-change: opacity;
		transition: opacity calc(var(--dur-enter) * 1.45) var(--ease-out);
	}
	[data-boost] > .lift {
		opacity: 1;
	}
	/* 25% of the window at 5x covers it with 12.5% to spare on each side; a translate in % is of the
	   small box, so 24% here is 6% of the window. */
	.drift {
		position: absolute;
		inset: 37.5%;
		background-size: 100% 100%;
		transform: scale(5);
		/* `--wash-*` is the most the wash may take before text stops reading (artroom). */
		--cap: min(0.6, var(--wash-dark));
	}
	:global(:root:not(.dark)) .drift {
		--cap: min(0.5, var(--wash-light));
	}
	.a {
		opacity: calc(var(--cap) * 0.8);
	}
	.b {
		opacity: calc(var(--cap) * 0.45);
		transform: rotate(180deg) scale(5.4);
	}
	/* Moving only at full motion; calm and off (and the system's reduced motion) get the still room. */
	@media (prefers-reduced-motion: no-preference) {
		:global(:root:not([data-motion='calm'], [data-motion='off'])) .drift {
			will-change: transform;
			animation: drift-a 31s steps(744) infinite alternate paused;
		}
		:global(:root:not([data-motion='calm'], [data-motion='off'])) .drift.b {
			animation-name: drift-b;
			animation-duration: 43s;
			animation-timing-function: steps(1032);
		}
		:global(:root:not([data-motion='calm'], [data-motion='off'])) [data-live] .drift {
			animation-play-state: running;
		}
	}
	@keyframes drift-a {
		from {
			transform: translate(-24%, -18%) rotate(-4deg) scale(5.2);
		}
		to {
			transform: translate(24%, 18%) rotate(6deg) scale(6);
		}
	}
	@keyframes drift-b {
		from {
			transform: translate(22%, -20%) rotate(172deg) scale(6.2);
		}
		to {
			transform: translate(-22%, 20%) rotate(194deg) scale(5.2);
		}
	}
</style>
