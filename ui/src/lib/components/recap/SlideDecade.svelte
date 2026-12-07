<script lang="ts">
	// The release decade most of the top songs' plays come from.
	import { t } from '$lib/i18n.svelte';
	import { decadeOf } from '$lib/recap';
	import Cover from './Cover.svelte';
	import { kicker } from './parts.svelte';
	import { percent } from './format';
	import { COL, H2, fit } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	// Only shown with a decade (slides.ts).
	const d = $derived(decadeOf(stats.topSongs)!);
	const songs = $derived(
		stats.topSongs.filter((x) => Math.floor(Number(x.song.year) / 10) * 10 === d.decade).slice(0, 3)
	);
	const fact = $derived(t('recap.decade_fact', { decade: d.decade, percent: percent(d.share) }));
</script>

<div
	class="pointer-events-none absolute -bottom-[0.18em] -left-[0.04em] whitespace-nowrap text-[min(42vh,30vw)] font-black leading-none opacity-[0.12]"
	aria-hidden="true"
>
	{d.decade}
</div>
<div class="relative m-auto w-full max-w-5xl px-24 py-20">
	<div class={COL}>
		{@render kicker(t('recap.decade_title'), 1)}
		<h2 class="rise mt-5 {H2}" style="--d:2;{fit(fact)}">{fact}</h2>
		<ul class="mt-10 flex gap-6">
			{#each songs as { song }, i (song.video_id)}
				<li class="pop min-w-0" style="--d:{4 + i}">
					<Cover src={song.thumbnail} cls="size-[min(26vh,13rem,22vw)]" />
					<div class="mt-3 w-[min(26vh,13rem,22vw)] truncate text-base font-bold">{song.title}</div>
					<div class="w-[min(26vh,13rem,22vw)] truncate text-sm font-semibold opacity-75">{song.year}</div>
				</li>
			{/each}
		</ul>
	</div>
</div>
