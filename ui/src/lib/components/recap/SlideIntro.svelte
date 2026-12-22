<script lang="ts">
	// The year, its top covers as polaroids, and the way in.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import { t } from '$lib/i18n.svelte';
	import { getRecap } from './context';
	import { fmt, num } from './format';
	import Cover from './Cover.svelte';
	import Sleeve from './Sleeve.svelte';
	import { BTN, LEAD, SPLIT } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// The history may start inside the year: plays were only kept for good from 1.3.0 on.
	const partial = $derived(stats.firstAt != null && stats.firstAt > r.since);
	const covers = $derived(
		[...new Set(stats.topSongs.map((s) => s.song.thumbnail).filter(Boolean))].slice(0, 5)
	);
</script>

<div class={SPLIT}>
	<!-- A size container, so the year is set to the width its column has. -->
	<div class="[container-type:inline-size]">
		<h1
			class="flex text-[min(13rem,36cqi)] font-semibold leading-[0.9] tracking-[-0.04em] tabular-nums"
			aria-label={String(r.year)}
		>
			{#each String(r.year) as ch, i (i)}
				<span class="drop inline-block" style="--d:{1 + i}" aria-hidden="true">{ch}</span>
			{/each}
		</h1>
		<p class="rise mt-4 {LEAD}" style="--d:5">{t('recap.intro_title')}</p>
		<p class="rise mt-2 opacity-65" style="--d:6">{t('recap.intro_sticker', { count: num(stats.songs) })}</p>
		{#if partial}
			<p class="rise mt-1 max-w-md text-sm opacity-65" style="--d:6">
				{t('recap.intro_partial', {
					date: fmt({ dateStyle: 'long' }).format(new Date(stats.firstAt! * 1000))
				})}
			</p>
		{/if}
		<button
			type="button"
			class="rise mt-8 {BTN}"
			style="--d:7;background:var(--ink);color:var(--bg)"
			onclick={() => r.go(1)}
		>
			{t('recap.start')}<HugeiconsIcon icon={ArrowRight01Icon} class="ico-fwd size-5" />
		</button>
	</div>
	<!-- The year's top covers, fanned behind the first one and its record. -->
	<div class="flex items-center justify-center [--s:min(40vh,24rem,30vw)]" aria-hidden="true">
		{#each covers.slice(1, 3).reverse() as src, i (src)}
			<div class="pop mr-[calc(var(--s)*-0.62)] shrink-0" style="--d:{2 + i}">
				<Cover {src} cls={i ? 'size-[calc(var(--s)*0.85)]' : 'size-[calc(var(--s)*0.75)]'} />
			</div>
		{/each}
		<div class="pop relative" style="--d:4"><Sleeve src={covers[0]} /></div>
	</div>
</div>
