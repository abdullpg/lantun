<script lang="ts">
	// The biggest of the artists first heard this year, when, and a few more.
	import { t } from '$lib/i18n.svelte';
	import Cover from './Cover.svelte';
	import { kicker, sticker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, plays } from './format';
	import { COL, H2, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with a new artist (slides.ts).
	const top = $derived(stats.newArtists[0]);
	const month = (at: number) => fmt({ month: 'long' }).format(new Date(at * 1000));
</script>

<div class="relative m-auto grid w-full max-w-7xl items-center gap-14 px-24 py-20 md:grid-cols-[auto_minmax(0,1fr)]">
	<div class="pop relative mx-auto" style="--d:3">
		<Cover src={r.data.artistArt({ ...top, thumbnail: null })} cls="size-[min(44vh,29rem,34vw)]" round />
		{@render sticker(plays(top.plays), '-right-[8%] -top-[4%] size-[min(16vh,9rem)] rotate-[10deg] text-lg', 6)}
	</div>
	<div class={COL}>
		{@render kicker(t('recap.discovery_title'), 1)}
		<p class="rise mt-5 text-xl font-semibold opacity-85" style="--d:2">
			{t('recap.discovery_lead', { month: month(top.firstAt) })}
		</p>
		<h2 class="rise mt-2 line-clamp-3 {H2}" style="--d:4;{fit(top.name)}">{top.name}</h2>
		<ul class="mt-8 space-y-3">
			{#each stats.newArtists.slice(1, 4) as a, i (a.id ?? a.name)}
				<li class="rise" style="--d:{6 + i}">
					<div class="truncate text-2xl font-extrabold">{a.name}</div>
					<div class="text-sm font-semibold opacity-75">{t('recap.discovery_found', { month: month(a.firstAt) })}</div>
				</li>
			{/each}
		</ul>
	</div>
</div>
