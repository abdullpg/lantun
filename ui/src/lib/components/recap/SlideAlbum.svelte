<script lang="ts">
	// The album of the year, its record sliding out and spinning.
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/library/thumb';
	import { listened } from '$lib/library/stats';
	import { kicker } from './parts.svelte';
	import { tag as localeTag } from './format';
	import Sleeve from './Sleeve.svelte';
	import { COL, POSTER, SPLIT, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const tag = $derived(localeTag());
	const top = $derived(stats.topAlbums[0]);
</script>

<div class={SPLIT}>
	<div class="spin-in flex rotate-5 justify-center [--s:min(48vh,29rem,32vw)]" style="--d:2"><Sleeve src={top.thumbnail} /></div>
	<div class={COL}>
		{@render kicker(t('recap.album_kicker'), 1)}
		<p class="rise mt-2 opacity-65" style="--d:2">{t('recap.album_lead')}</p>
		<h2 class="slap mt-3 line-clamp-3 origin-left {POSTER}" style="--d:4;{fit(top.title)}">{top.title}</h2>
		<p class="rise mt-2 truncate text-xl opacity-65" style="--d:5">{top.artist}</p>
		<p class="slap pop-sticker mt-4 inline-block -rotate-2 px-4 py-2 tabular-nums" style="--d:6">{listened(top.secs, tag)}</p>
		{#if stats.topAlbums.length > 1}
			<ol class="mt-8 grid max-w-lg grid-cols-4 gap-4">
				{#each stats.topAlbums.slice(1, 5) as a, i (a.id)}
					<li class="pop min-w-0 {['-rotate-5', 'translate-y-2 rotate-3', '-rotate-2', 'translate-y-2 rotate-6'][i]}" style="--d:{7 + i}">
						<img src={thumb(a.thumbnail, 200)} alt="" draggable="false" class="aspect-square w-full rounded-xl object-cover shadow-lg" />
						<div class="mt-2 truncate text-sm font-semibold">{a.title}</div>
						<div class="text-xs tabular-nums opacity-55">#{i + 2}</div>
					</li>
				{/each}
			</ol>
		{/if}
	</div>
</div>
