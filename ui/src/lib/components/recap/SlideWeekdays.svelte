<script lang="ts">
	// The week: seven bars, Sunday first as the stats count it.
	import { t } from '$lib/i18n.svelte';
	import { byWeekday } from '$lib/library/recap';
	import { listened } from '$lib/library/stats';
	import { kicker } from './parts.svelte';
	import { fmt, tag } from './format';
	import { CENTER, POSTER } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const w = $derived(byWeekday(stats.hours));
	const max = $derived(Math.max(...w.secs, 1));
	// 4 January 2026 is a Sunday.
	const name = (d: number) => fmt({ weekday: 'long' }).format(new Date(2026, 0, 4 + d));
</script>

<div class={CENTER}>
	{@render kicker(t('recap.weekdays_title'))}
	{#if w.busiest !== null}
		<p class="rise mt-4 text-sm opacity-65" style="--d:1">{t('recap.busiest_weekday')}</p>
		<h2 class="slap {POSTER} origin-center!" style="--d:2;font-size:clamp(3.5rem,min(11vw,17vh),10rem)">{name(w.busiest)}</h2>
	{/if}
	<ol class="plate mt-6 flex w-full max-w-3xl flex-col gap-[min(1.6vh,0.875rem)] rounded-3xl px-8 py-6 text-left">
		{#each w.secs as secs, d (d)}
			<li class="grid grid-cols-[7rem_minmax(0,1fr)_7.5rem] items-center gap-4 text-sm">
				<span class="truncate">{name(d)}</span>
				<span class="h-2 rounded-full bg-white/10" aria-hidden="true">
					<span
						class="grow-x block h-full rounded-full {d === w.busiest ? 'bg-(--pop)' : 'bg-white/35'}"
						style="width:{(secs / max) * 100}%;--d:{3 + d}"
					></span>
				</span>
				<span class="whitespace-nowrap text-right tabular-nums opacity-65">{listened(secs, tag())}</span>
			</li>
		{/each}
	</ol>
</div>
