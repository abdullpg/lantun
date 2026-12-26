<script lang="ts">
	// The year, its top covers thrown down like photos, and the way in.
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowRight01Icon } from '@hugeicons/core-free-icons';
	import { t } from '$lib/i18n.svelte';
	import { getRecap } from './context';
	import { fmt, num } from './format';
	import Cover from './Cover.svelte';
	import Sleeve from './Sleeve.svelte';
	import { kicker } from './parts.svelte';
	import { BTN, POSTER, SPLIT } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// The history may start inside the year: plays were only kept for good from 1.3.0 on.
	const partial = $derived(stats.firstAt != null && stats.firstAt > r.since);
	const covers = $derived(
		[...new Set(stats.topSongs.map((s) => s.song.thumbnail).filter(Boolean))].slice(0, 5)
	);
	// Each digit lands at its own angle.
	const TILT = [-7, 4, -3, 6];
</script>

<div class={SPLIT}>
	<!-- A size container, so the year is set to the width its column has. -->
	<div class="[container-type:inline-size]">
		{@render kicker(t('recap.intro_kicker'), 0)}
		<h1
			class="mt-2 flex text-[min(17rem,45cqi,34vh)] font-bold leading-[0.85] tracking-[-0.06em] tabular-nums"
			aria-label={String(r.year)}
		>
			{#each String(r.year) as ch, i (i)}
				<span class="drop inline-block" style="--d:{1 + i};rotate:{TILT[i % 4]}deg" aria-hidden="true">{ch}</span>
			{/each}
		</h1>
		<p class="rise mt-6 {POSTER}" style="--d:5;font-size:clamp(1.75rem,min(9cqi,7vh),3.5rem)">{t('recap.intro_title')}</p>
		<p class="slap pop-sticker mt-5 inline-block rotate-3 px-4 py-2 tabular-nums" style="--d:8">
			{t('recap.intro_sticker', { count: num(stats.songs) })}
		</p>
		{#if partial}
			<p class="rise mt-3 max-w-md text-sm opacity-65" style="--d:6">
				{t('recap.intro_partial', {
					date: fmt({ dateStyle: 'long' }).format(new Date(stats.firstAt! * 1000))
				})}
			</p>
		{/if}
		<div class="mt-7">
			<button
				type="button"
				class="rise {BTN}"
				style="--d:7;background:var(--ink);color:var(--bg)"
				onclick={() => r.go(1)}
			>
				{t('recap.start')}<HugeiconsIcon icon={ArrowRight01Icon} class="ico-fwd size-5" />
			</button>
		</div>
	</div>
	<!-- The year's top covers, scattered under the first one and its record. -->
	<div class="relative flex min-h-[50vh] items-center justify-center [--s:min(38vh,23rem,28vw)]" aria-hidden="true">
		{#each covers.slice(1, 5) as src, i (src)}
			<div class="absolute {['-translate-x-[72%] -translate-y-[38%] -rotate-12', 'translate-x-[68%] -translate-y-[46%] rotate-9', '-translate-x-[64%] translate-y-[44%] rotate-6', 'translate-x-[70%] translate-y-[40%] -rotate-8'][i]}">
				<div class="pop" style="--d:{2 + i}">
					<Cover {src} cls="size-[calc(var(--s)*0.56)]" />
				</div>
			</div>
		{/each}
		<div class="spin-in relative -rotate-5" style="--d:6"><Sleeve src={covers[0]} /></div>
	</div>
</div>
