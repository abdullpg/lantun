<script lang="ts">
	// The minutes, rolled up, and three facts about the days.
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import { Calendar03Icon, FireIcon, MusicNote01Icon } from '@hugeicons/core-free-icons';
	import RecapOdometer from '../RecapOdometer.svelte';
	import { t } from '$lib/i18n.svelte';
	import { motionMs } from '$lib/theme.svelte';
	import { backToBack, biggestDay, longestRun } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { getRecap } from './context';
	import { fmt, long, num, tag as localeTag, unitWord } from './format';
	import { CENTER, LEAD } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const tag = $derived(localeTag());
	const minutes = $derived(Math.round(stats.secs / 60));
	const days = $derived(stats.days);
	const big = $derived(biggestDay(days));
	const streak = $derived(longestRun(days));
	// Days the year has had so far, from where counting started.
	const dayCount = $derived.by(() => {
		const from = Math.max(r.since, stats.firstAt ?? r.since) * 1000;
		const to = Math.min(r.until * 1000 - 1, Date.now());
		const midnight = (ms: number) => new Date(new Date(ms).toDateString()).getTime();
		return Math.round((midnight(to) - midnight(from)) / 864e5) + 1;
	});
	const topSong = $derived(stats.topSongs[0]);
	const repeats = $derived(topSong ? backToBack(stats.secs, topSong.song.duration) : 0);
	// With Motion off the number is shown at rest.
	const still = $derived(motionMs(1) === 0);
	// The minutes roll once the slide is up: the strip has to be drawn at zero first.
	let rolled = $state(false);
	$effect(() => {
		let frame = requestAnimationFrame(() => (frame = requestAnimationFrame(() => (rolled = true))));
		return () => cancelAnimationFrame(frame);
	});
</script>

{#snippet fact(icon: IconSvgElement, label: string, value: string, detail: string | undefined, d: number)}
	<div class="rise plate rounded-3xl px-6 py-5 text-left" style="--d:{d}">
		<div class="flex items-center gap-2 text-sm opacity-65">
			<HugeiconsIcon {icon} class="size-4 text-(--pop)" />{label}
		</div>
		<div class="mt-2 text-2xl font-semibold tabular-nums">{value}</div>
		{#if detail}<div class="mt-1 text-sm opacity-65">{detail}</div>{/if}
	</div>
{/snippet}

<div class={CENTER}>
	<p class="rise {LEAD}" style="--d:0">{t('recap.time_lead')}</p>
	<p class="pop mt-2 flex items-baseline justify-center gap-4" style="--d:1">
		<span class="odometer text-[clamp(4.5rem,13vw,12.5rem)] font-semibold tracking-[-0.04em]">
			<RecapOdometer value={minutes} {tag} run={rolled || still} />
		</span>
		<span class="text-[clamp(1.25rem,2.6vw,2.5rem)] font-medium opacity-70">{unitWord('minute', minutes)}</span>
	</p>
	<p class="rise mt-3 max-w-2xl text-lg opacity-70" style="--d:9">
		{repeats >= 2 && topSong
			? t('recap.time_repeat', { song: topSong.song.title, count: num(repeats) })
			: t('recap.time_hours', { hours: long('hour', Math.round(minutes / 60)) })}
	</p>
	<div class="mt-8 grid w-full max-w-3xl gap-4 sm:grid-cols-3">
		{@render fact(
			Calendar03Icon,
			t('recap.active_days'),
			num(days.length),
			days.length >= dayCount
				? t('recap.every_day')
				: t('recap.active_days_of', { count: num(dayCount) }),
			10
		)}
		{@render fact(FireIcon, t('recap.longest_streak'), long('day', streak), undefined, 11)}
		{#if big}
			{@render fact(
				MusicNote01Icon,
				t('recap.biggest_day'),
				fmt({ month: 'long', day: 'numeric' }).format(big.date),
				`${listened(big.secs, tag)}. ${t('recap.biggest_day_hint')}`,
				12
			)}
		{/if}
	</div>
</div>
