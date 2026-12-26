<script lang="ts">
	// Theater's living backdrop. The wash is the bitmap `artroom.svelte.ts` blurred once per track;
	// here it is only moved: two layers a quarter of the window each, scaled up, drifting on long CSS
	// keyframes. `steps()` holds them to 24 changes a second, so the compositor has nothing to redo on
	// the other vsyncs. No filter, no JS clock; transform and opacity only.
	import { fade } from 'svelte/transition';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { subscribeSpectrum, tapSpectrum } from '$lib/audio/spectrum.svelte';
	import { meanBetween } from '$lib/audio/viz';

	let {
		wash,
		washVars,
		mesh,
		glow,
		live,
		boost,
		heavy,
		visible,
		aurora
	}: {
		wash: string | null;
		washVars: string;
		mesh: string;
		glow: string;
		/** False while nobody can see it or the song is paused: everything stops where it is. */
		live: boolean;
		/** F1: the room comes up once. */
		boost: boolean;
		/** "Theater effects" (and full motion): aurora, bass bloom. */
		heavy: boolean;
		visible: boolean;
		/** Blob colours for the aurora (artroom). */
		aurora: string[];
	} = $props();

	// With effects on, ask for the spectrum feed. Not tied to `live`: a pause must not rebuild the
	// player's filter chain (silence sends nothing anyway).
	$effect(() => {
		if (heavy && visible) return subscribeSpectrum(() => {});
	});

	// The bass light. A tap: with effects off it shows only when something else already has the
	// spectrum filter on.
	let bass: HTMLElement;
	$effect(() => {
		if (!live || !motionMs(1)) return;
		const el = bass;
		const strong = heavy;
		let level = 0;
		const stop = tapSpectrum((db) => {
			// 50 to 160 Hz, -45..-12 dBFS.
			const now = meanBetween(db, 50, 160);
			const v = Math.min(1, Math.max(0, (now + 45) / 33));
			level += (v - level) * (v > level ? 0.5 : 0.15);
			el.style.opacity = (level * (strong ? 0.7 : 0.22)).toFixed(3);
			if (strong) el.style.transform = `scale(${(3.4 + level * 1.4).toFixed(2)})`;
		});
		return () => {
			stop();
			el.style.opacity = '0';
			el.style.transform = '';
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
			<div transition:fade={{ duration: motionMs(heavy ? 1400 : 700) }} class="absolute inset-0" style={washVars}>
				<div class="drift a" style="background-image:url({wash})"></div>
				<div class="drift b" style="background-image:url({wash})"></div>
			</div>
		{/key}
	{/if}
	{#if heavy}
		{#key aurora.join()}
			<div transition:fade={{ duration: motionMs(1400) }} class="aurora absolute inset-0">
				{#each aurora as colour, i (i)}
					<div class="blob b{i}" style="background-image:radial-gradient(closest-side, {colour}, transparent)"></div>
				{/each}
			</div>
		{/key}
	{/if}
	<!-- The room light: soft blobs off the cover's own colour. Painted fills, and still. -->
	<!-- Gradients can't transition, so a new cover's light fades in over the old one. -->
	{#key mesh}
		<div transition:fade={{ duration: motionMs(1100) }} class="absolute inset-0">
			<div class="absolute -inset-[15%]" style="background-image:{mesh}"></div>
			<div class="lift absolute inset-0" style="background-image:{mesh}"></div>
		</div>
	{/key}
	<div bind:this={bass} class="bass opacity-0" style="background-image:{glow}"></div>
</div>

<style>
	/* F1's lift is a second coat of the room light fading in. Don't scale this room instead: scaling
	   the box that holds the moving layers cost two frames in three on F1 (measured). */
	.lift {
		opacity: 0;
		will-change: opacity;
		transition: opacity calc(var(--dur-enter) * 1.45) var(--ease-out);
	}
	[data-boost] .lift {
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
	/* Painted gradients on small boxes scaled up: cheap textures, only transforms move. */
	.bass {
		position: absolute;
		inset: 37.5%;
		transform: scale(4);
	}
	.blob {
		position: absolute;
		inset: 37.5%;
		will-change: transform;
		animation: aurora-a 19s steps(456) infinite alternate paused;
	}
	.blob.b1 {
		animation: aurora-b 23s steps(552) infinite alternate paused;
	}
	.blob.b2 {
		animation: aurora-c 29s steps(696) infinite alternate paused;
	}
	:global(:root:not(.dark)) .aurora {
		opacity: 0.55;
	}
	[data-live] .blob {
		animation-play-state: running;
	}
	@keyframes aurora-a {
		from {
			transform: translate(-115%, -80%) scale(2.4);
		}
		to {
			transform: translate(20%, 30%) scale(3.3);
		}
	}
	@keyframes aurora-b {
		from {
			transform: translate(115%, -40%) scale(3);
		}
		to {
			transform: translate(-30%, 85%) scale(2.2);
		}
	}
	@keyframes aurora-c {
		from {
			transform: translate(50%, 100%) scale(2.2);
		}
		to {
			transform: translate(-90%, -10%) scale(3.2);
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
