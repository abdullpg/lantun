<script lang="ts">
	// The year month by month: twelve bars, the busiest in the pop colour.
	import { t } from '$lib/i18n.svelte';
	import { byMonth } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { kicker } from './parts.svelte';
	import { fmt, tag } from './format';
	import { CENTER, H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const m = $derived(byMonth(stats.days));
	const max = $derived(Math.max(...m.minutes, 1));
	// Only shown with two months of listening (slides.ts), so there is a busiest one.
	const top = $derived(m.busiest!);
	const name = (i: number, month: 'long' | 'short') => fmt({ month }).format(new Date(2026, i, 1));
	const time = (i: number) => listened(m.minutes[i] * 60, tag());
</script>

<div class={CENTER}>
	{@render kicker(t('recap.months_title'))}
	<p class="rise mt-4 text-sm opacity-65" style="--d:1">{t('recap.busiest_month')}</p>
	<h2 class="rise {H2}" style="--d:1;font-size:clamp(2.75rem,min(8vw,11vh),6rem)">{name(top, 'long')}</h2>
	<p class="rise mt-2 text-lg opacity-70" style="--d:2">
		{t('recap.busiest_month_fact', { month: name(top, 'long'), time: time(top) })}
	</p>
	<ol class="plate mt-8 flex h-[min(34vh,19rem)] w-full max-w-3xl gap-[clamp(0.5rem,1.4vw,1.125rem)] rounded-3xl px-8 pb-4 pt-6">
		{#each m.minutes as minutes, i (i)}
			<li class="flex min-w-0 flex-1 flex-col items-center">
				<span class="sr-only">{name(i, 'long')}: {time(i)}</span>
				<div class="flex w-full flex-1 items-end justify-center" aria-hidden="true">
					<div
						class="grow-y w-full rounded-lg {i === top ? 'bg-(--pop)' : 'bg-white/22'}"
						style="height:{minutes ? Math.max(2, (minutes / max) * 100) : 0}%;--d:{3 + i / 2}"
					></div>
				</div>
				<span class="mt-2 text-xs opacity-65" aria-hidden="true">{name(i, 'short')}</span>
			</li>
		{/each}
	</ol>
</div>
