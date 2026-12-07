<script lang="ts">
	// The year month by month: twelve bars, the busiest in the pop colour.
	import { t } from '$lib/i18n.svelte';
	import { byMonth } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { kicker } from './parts.svelte';
	import { fmt, tag } from './format';
	import { H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const m = $derived(byMonth(stats.days));
	const max = $derived(Math.max(...m.minutes, 1));
	// Only shown with two months of listening (slides.ts), so there is a busiest one.
	const top = $derived(m.busiest!);
	const name = (i: number, month: 'long' | 'short') => fmt({ month }).format(new Date(2026, i, 1));
	const time = (i: number) => listened(m.minutes[i] * 60, tag());
</script>

<div class="relative m-auto flex w-full max-w-5xl flex-col px-24 py-20">
	<div>{@render kicker(t('recap.months_title'))}</div>
	<p class="rise mt-6 text-xs font-extrabold uppercase tracking-[0.18em] opacity-70" style="--d:1">
		{t('recap.busiest_month')}
	</p>
	<h2 class="rise mt-1 {H2}" style="--d:1;font-size:clamp(3rem,9vw,7rem);color:var(--pop)">{name(top, 'long')}</h2>
	<p class="rise mt-2 text-xl font-semibold" style="--d:2">
		{t('recap.busiest_month_fact', { month: name(top, 'long'), time: time(top) })}
	</p>
	<ol class="mt-10 flex h-[min(32vh,18rem)] gap-[clamp(0.5rem,1.6vw,1.25rem)]">
		{#each m.minutes as minutes, i (i)}
			<li class="flex min-w-0 flex-1 flex-col items-center">
				<span class="sr-only">{name(i, 'long')}: {time(i)}</span>
				<div class="flex w-full flex-1 items-end justify-center" aria-hidden="true">
					<div
						class="grow-y w-full max-w-8 rounded-t-md {i === top ? '' : 'bg-current/35'}"
						style="height:{minutes ? Math.max(2, (minutes / max) * 100) : 0}%;--d:{3 + i / 2};{i === top
							? 'background:var(--pop)'
							: ''}"
					></div>
				</div>
				<span class="mt-2 text-xs font-bold uppercase opacity-75" aria-hidden="true">{name(i, 'short')}</span>
			</li>
		{/each}
	</ol>
</div>
