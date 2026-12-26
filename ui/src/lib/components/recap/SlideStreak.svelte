<script lang="ts">
	// The longest run of days in the year, a tile for each so the chain can be seen unbroken, and
	// the one day with the most music.
	import { t } from '$lib/i18n.svelte';
	import { biggestDay, longestRun } from '$lib/library/recap';
	import { listened } from '$lib/library/stats';
	import Echo from './Echo.svelte';
	import { kicker } from './parts.svelte';
	import { fmt, num, tag } from './format';
	import { CENTER, POSTER } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const streak = $derived(longestRun(stats.days));
	const big = $derived(biggestDay(stats.days));
	// Past this many the tiles stop being countable.
	const TILES = 60;
</script>

<Echo text="{num(streak)} {num(streak)} {num(streak)} {num(streak)}" cls="-left-[6vw] top-[22%] text-[52vh]" tilt={-12} />
<div class={CENTER}>
	{@render kicker(t('recap.streak_title'))}
	<!-- Said by the line under it. -->
	<p class="slap -rotate-8 text-[min(36vh,19rem)] font-bold leading-[0.9] tracking-[-0.06em] tabular-nums text-(--pop)" style="--d:1" aria-hidden="true">
		{num(streak)}
	</p>
	<h2 class="rise {POSTER} origin-center!" style="--d:3;font-size:clamp(1.75rem,min(5vw,7vh),4rem)">
		{t('recap.streak_fact', { days: num(streak) })}
	</h2>
	<div class="mt-6 flex max-w-xl flex-wrap justify-center gap-1.5" aria-hidden="true">
		{#each { length: Math.min(streak, TILES) }, i (i)}
			<span class="pop size-6 rounded-md bg-(--pop)" style="--d:{4 + i / 3};rotate:{((i * 37) % 17) - 8}deg"></span>
		{/each}
	</div>
	{#if big}
		<div class="mt-8 rotate-3">
			<div class="drop ink-sticker px-7 py-4" style="--d:8">
				<p class="text-sm font-medium opacity-70">{t('recap.biggest_day')}</p>
				<p class="text-2xl">{fmt({ weekday: 'long', month: 'long', day: 'numeric' }).format(big.date)}</p>
				<p class="text-sm font-medium opacity-70">{listened(big.secs, tag())}</p>
			</div>
		</div>
	{/if}
</div>
