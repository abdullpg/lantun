<script lang="ts">
	// The album of the year, its record sliding out and spinning.
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/thumb';
	import { listened } from '$lib/stats';
	import Cover from './Cover.svelte';
	import { halftone, kicker } from './parts.svelte';
	import { tag as localeTag } from './format';
	import { COL, H2, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const tag = $derived(localeTag());
	const top = $derived(stats.topAlbums[0]);
</script>

{@render halftone('-right-[8%] -bottom-[20%] size-[60vmin]')}
<div class="relative m-auto grid w-full max-w-7xl items-center gap-14 px-24 py-20 md:grid-cols-[auto_minmax(0,1fr)]">
	<!-- The sleeve, its record sliding half out and spinning. -->
	<div class="relative mx-auto md:mr-[min(22vh,12rem)]">
		<!-- An explicit size: a square made from an aspect ratio on an absolutely placed
		     box came out oval in WebKit, and an oval spins off its centre. -->
		<div class="record-out absolute inset-y-0 left-[46%] flex items-center" aria-hidden="true">
			<div class="record spin relative size-[min(41vh,27rem)] shrink-0 rounded-full shadow-xl">
				{#if top.thumbnail}
					<!-- Sized, not just inset: an image keeps its own size between insets. -->
					<img
						src={thumb(top.thumbnail, 200)}
						alt=""
						draggable="false"
						class="absolute left-[33%] top-[33%] size-[34%] rounded-full object-cover"
					/>
				{/if}
				<span class="absolute inset-[48.5%] rounded-full" style="background:var(--bg)"></span>
			</div>
		</div>
		<div class="pop relative" style="--d:2"><Cover src={top.thumbnail} cls="size-[min(44vh,29rem)]" /></div>
	</div>
	<div class={COL}>
		{@render kicker(t('recap.album_kicker'), 1)}
		<p class="rise mt-5 text-xl font-semibold opacity-85" style="--d:2">{t('recap.album_lead')}</p>
		<h2 class="rise mt-2 line-clamp-3 {H2}" style="--d:4;{fit(top.title)}">{top.title}</h2>
		<p class="rise mt-3 truncate text-xl font-semibold opacity-85" style="--d:5">{top.artist}</p>
		<p
			class="rise mt-5 inline-flex rounded-full px-4 py-1.5 text-sm font-extrabold"
			style="--d:6;background:var(--ink);color:var(--bg)"
		>
			{listened(top.secs, tag)}
		</p>
		{#if stats.topAlbums.length > 1}
			<ol class="mt-10 grid max-w-lg grid-cols-4 gap-4">
				{#each stats.topAlbums.slice(1, 5) as a, i (a.id)}
					<li class="pop min-w-0" style="--d:{7 + i};rotate:{[-4, 3, -2, 4][i]}deg">
						<div class="relative">
							<img
								src={thumb(a.thumbnail, 200)}
								alt=""
								draggable="false"
								class="aspect-square w-full rounded-md object-cover shadow-lg"
							/>
							<span
								class="absolute -left-2 -top-2 grid size-7 place-items-center rounded-full text-sm font-black"
								style="background:var(--pop);color:var(--pop-ink)">{i + 2}</span
							>
						</div>
						<div class="mt-2 truncate text-sm font-bold">{a.title}</div>
					</li>
				{/each}
			</ol>
		{/if}
	</div>
</div>

<style>
	/* `.spin` loops only while this slide is up (Recap.svelte stops it unless Motion is Full). */
	.record {
		background:
			conic-gradient(
				from 30deg,
				transparent 0 10%,
				rgb(255 255 255 / 0.1) 15%,
				transparent 20% 60%,
				rgb(255 255 255 / 0.1) 65%,
				transparent 70%
			),
			radial-gradient(circle closest-side, transparent 0 34%, #0b0b0b 34.5% 39%, transparent 39.5%),
			repeating-radial-gradient(circle, #141414 0 1.5px, #232323 2px 3.5px);
	}
	.record-out {
		animation: recap-record-out calc(var(--dur-enter) * 2.083) cubic-bezier(0.2, 0.8, 0.2, 1)
			calc(var(--dur-enter) * 0.729) both; /* 1 s after 350 ms */
	}
	.spin {
		animation: recap-spin 4s linear infinite;
	}
	@keyframes recap-record-out {
		from {
			translate: -32% 0;
		}
	}
	@keyframes recap-spin {
		to {
			rotate: 360deg;
		}
	}
</style>
