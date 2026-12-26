<script lang="ts">
	// The year month by month: the busiest one named across the chart, its bar in the pop colour.
	import { t } from '$lib/i18n.svelte';
	import { byMonth } from '$lib/library/recap';
	import { listened } from '$lib/library/stats';
	import { kicker } from './parts.svelte';
	import { fmt, tag } from './format';
	import { CENTER, POSTER } from './ui';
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
	<h2 class="slap mt-3 {POSTER} origin-center!" style="--d:2;font-size:clamp(4rem,min(14vw,21vh),12rem)">{name(top, 'long')}</h2>
	<p class="rise pop-sticker -mt-1 inline-block rotate-2 px-4 py-2" style="--d:5">
		{t('recap.busiest_month_fact', { month: name(top, 'long'), time: time(top) })}
	</p>
	<ol class="mt-8 flex h-[min(34vh,19rem)] w-full max-w-4xl gap-[clamp(0.5rem,1.4vw,1.125rem)] border-b-2 border-white/15">
		{#each m.minutes as minutes, i (i)}
			<li class="relative flex min-w-0 flex-1 flex-col items-center">
				<span class="sr-only">{name(i, 'long')}: {time(i)}</span>
				<div class="flex w-full flex-1 items-end justify-center" aria-hidden="true">
					<div
						class="grow-y w-full rounded-t-xl {i === top ? 'bg-(--pop)' : 'bg-white/18'}"
						style="height:{minutes ? Math.max(2, (minutes / max) * 100) : 0}%;--d:{3 + i / 2}"
					></div>
				</div>
				<span class="absolute top-full mt-2 text-xs {i === top ? 'font-bold text-(--pop)' : 'opacity-65'}" aria-hidden="true">{name(i, 'short')}</span>
			</li>
		{/each}
	</ol>
	<div class="h-6"></div>
</div>
