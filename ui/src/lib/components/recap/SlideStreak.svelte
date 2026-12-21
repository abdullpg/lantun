<script lang="ts">
	// The longest run of days in the year, and the one day with the most music.
	import { t } from '$lib/i18n.svelte';
	import { biggestDay, longestRun } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { kicker } from './parts.svelte';
	import { fmt, num, tag } from './format';
	import { CENTER, H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const streak = $derived(longestRun(stats.days));
	const big = $derived(biggestDay(stats.days));
</script>

<div class={CENTER}>
	{@render kicker(t('recap.streak_title'))}
	<!-- Said by the line under it. -->
	<p class="pop mt-2 text-[min(30vh,15rem)] font-semibold leading-none tracking-[-0.04em] tabular-nums" style="--d:1" aria-hidden="true">
		{num(streak)}
	</p>
	<h2 class="rise {H2} text-[clamp(1.5rem,3vw,2.5rem)]" style="--d:3">
		{t('recap.streak_fact', { days: num(streak) })}
	</h2>
	{#if big}
		<div class="rise plate mt-8 rounded-3xl px-8 py-5" style="--d:5">
			<p class="text-sm opacity-65">{t('recap.biggest_day')}</p>
			<p class="mt-1 text-2xl font-semibold">{fmt({ weekday: 'long', month: 'long', day: 'numeric' }).format(big.date)}</p>
			<p class="text-sm opacity-65">{listened(big.secs, tag())}</p>
		</div>
	{/if}
</div>
