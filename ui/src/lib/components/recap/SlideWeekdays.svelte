<script lang="ts">
	// The week: seven bars, Sunday first as the stats count it.
	import { t } from '$lib/i18n.svelte';
	import { byWeekday } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { kicker } from './parts.svelte';
	import { fmt, tag } from './format';
	import { H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const w = $derived(byWeekday(stats.hours));
	const max = $derived(Math.max(...w.secs, 1));
	// 4 January 2026 is a Sunday.
	const name = (d: number) => fmt({ weekday: 'long' }).format(new Date(2026, 0, 4 + d));
</script>

<div class="relative m-auto flex w-full max-w-4xl flex-col px-24 py-20">
	<div>{@render kicker(t('recap.weekdays_title'))}</div>
	{#if w.busiest !== null}
		<p class="rise mt-6 text-xs font-extrabold uppercase tracking-[0.18em] opacity-70" style="--d:1">
			{t('recap.busiest_weekday')}
		</p>
		<h2 class="rise mt-1 {H2}" style="--d:1;font-size:clamp(2.75rem,min(8vw,11vh),6rem);color:var(--pop)">
			{name(w.busiest)}
		</h2>
	{/if}
	<ol class="mt-6 flex flex-col gap-[min(1.4vh,0.75rem)]">
		{#each w.secs as secs, d (d)}
			<li class="grid grid-cols-[7.5rem_minmax(0,1fr)_8rem] items-center gap-4 text-base font-bold">
				<span class="truncate">{name(d)}</span>
				<span class="h-[min(3vh,1.25rem)]" aria-hidden="true">
					<span
						class="grow-x block h-full rounded-r-md {d === w.busiest ? '' : 'bg-current/35'}"
						style="width:{(secs / max) * 100}%;--d:{3 + d};{d === w.busiest ? 'background:var(--pop)' : ''}"
					></span>
				</span>
				<span class="whitespace-nowrap text-right tabular-nums opacity-80">{listened(secs, tag())}</span>
			</li>
		{/each}
	</ol>
</div>
