<script lang="ts">
	// The longest run of days in the year, and the one day with the most music.
	import { t } from '$lib/i18n.svelte';
	import { biggestDay, longestRun } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { halftone, kicker } from './parts.svelte';
	import { fmt, num, tag } from './format';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const streak = $derived(longestRun(stats.days));
	const big = $derived(biggestDay(stats.days));
</script>

{@render halftone('-right-[10%] -top-[18%] size-[60vmin]')}
<div class="relative m-auto flex w-full max-w-5xl flex-col items-center px-24 py-20 text-center">
	{@render kicker(t('recap.streak_title'))}
	<!-- Said by the line under it. -->
	<p class="odometer pop mt-4 text-[min(30vh,16rem)] font-bold leading-none tracking-tight" style="--d:1" aria-hidden="true">
		{num(streak)}
	</p>
	<h2 class="rise text-[clamp(1.75rem,3.5vw,3rem)] font-black tracking-tight" style="--d:3">
		{t('recap.streak_fact', { days: num(streak) })}
	</h2>
	{#if big}
		<div
			class="rise mt-8 rotate-[-1.5deg] rounded-2xl px-7 py-4 shadow-[0_12px_30px_-10px_rgb(0_0_0/0.45)]"
			style="background:var(--ink);color:var(--bg);--d:5"
		>
			<p class="text-xs font-bold uppercase tracking-wider opacity-75">{t('recap.biggest_day')}</p>
			<p class="mt-1 text-2xl font-black">{fmt({ weekday: 'long', month: 'long', day: 'numeric' }).format(big.date)}</p>
			<p class="text-sm font-medium opacity-75">{listened(big.secs, tag())}</p>
		</div>
	{/if}
</div>
