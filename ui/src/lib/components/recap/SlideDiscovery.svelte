<script lang="ts">
	// The biggest of the artists first heard this year, when, and a few more.
	import { t } from '$lib/i18n.svelte';
	import Cover from './Cover.svelte';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, plays } from './format';
	import { COL, POSTER, SPLIT, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with a new artist (slides.ts).
	const top = $derived(stats.newArtists[0]);
	const month = (at: number) => fmt({ month: 'long' }).format(new Date(at * 1000));
</script>

<div class={SPLIT}>
	<div class="relative justify-self-center">
		<div class="spin-in" style="--d:3">
			<Cover src={r.data.artistArt({ ...top, thumbnail: null })} cls="size-[min(46vh,28rem,34vw)]" round />
		</div>
		<span class="slap pop-sticker absolute -bottom-2 -right-3 inline-block -rotate-12 px-5 py-2 text-[clamp(1.25rem,2.4vw,2rem)]" style="--d:8">{month(top.firstAt)}</span>
	</div>
	<div class={COL}>
		{@render kicker(t('recap.discovery_title'), 1)}
		<p class="rise mt-2 opacity-65" style="--d:2">{t('recap.discovery_lead', { month: month(top.firstAt) })}</p>
		<h2 class="slap mt-3 line-clamp-3 origin-left {POSTER}" style="--d:4;{fit(top.name)}">{top.name}</h2>
		<p class="slap ink-sticker mt-4 inline-block rotate-2 px-4 py-2 tabular-nums" style="--d:6">{plays(top.plays)}</p>
		{#if stats.newArtists.length > 1}
			<ul class="plate mt-6 divide-y divide-white/8 rounded-3xl px-6 py-2">
				{#each stats.newArtists.slice(1, 4) as a, i (a.id ?? a.name)}
					<li class="rise py-3" style="--d:{6 + i}">
						<div class="truncate text-lg font-semibold">{a.name}</div>
						<div class="text-sm opacity-65">{t('recap.discovery_found', { month: month(a.firstAt) })}</div>
					</li>
				{/each}
			</ul>
		{/if}
	</div>
</div>
