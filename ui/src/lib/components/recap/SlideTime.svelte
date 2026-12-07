<script lang="ts">
	// The minutes, rolled up, and three facts about the days.
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import { Calendar03Icon, FireIcon, MusicNote01Icon } from '@hugeicons/core-free-icons';
	import RecapOdometer from '../RecapOdometer.svelte';
	import { t } from '$lib/i18n.svelte';
	import { motionMs } from '$lib/theme.svelte';
	import { backToBack, biggestDay, longestRun } from '$lib/recap';
	import { listened } from '$lib/stats';
	import { halftone } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, long, num, tag as localeTag, unitWord } from './format';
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

{#snippet fact(icon: IconSvgElement, label: string, value: string, detail: string | undefined, d: number, tilt: number)}
	<div
		class="rise rounded-2xl px-5 py-4 text-left shadow-[0_12px_30px_-10px_rgb(0_0_0/0.45)]"
		style="background:var(--ink);color:var(--bg);rotate:{tilt}deg;--d:{d}"
	>
		<div class="flex items-center gap-1.5 text-xs font-bold uppercase tracking-wider opacity-75">
			<HugeiconsIcon {icon} class="size-3.5" />{label}
		</div>
		<div class="mt-1.5 text-2xl font-black tabular-nums">{value}</div>
		{#if detail}<div class="mt-0.5 text-sm font-medium opacity-75">{detail}</div>{/if}
	</div>
{/snippet}

{@render halftone('-left-[8%] -top-[15%] size-[55vmin]')}
{@render halftone('-bottom-[25%] -right-[5%] size-[65vmin]')}
<div class="relative m-auto flex w-full max-w-5xl flex-col items-center px-24 py-20 text-center">
	<p class="rise text-[clamp(1.25rem,2.4vw,2rem)] font-extrabold" style="--d:0">{t('recap.time_lead')}</p>
	<p class="odometer pop mt-4 text-[clamp(5rem,15vw,13rem)] font-bold tracking-tight" style="--d:1">
		<RecapOdometer value={minutes} {tag} run={rolled || still} />
	</p>
	<p class="rise -mt-1 text-[clamp(1.75rem,3.5vw,3rem)] font-black uppercase tracking-tight" style="--d:2">
		{unitWord('minute', minutes)}
	</p>
	<p class="rise mt-5 max-w-2xl text-xl font-semibold" style="--d:9">
		{repeats >= 2 && topSong
			? t('recap.time_repeat', { song: topSong.song.title, count: num(repeats) })
			: t('recap.time_hours', { hours: long('hour', Math.round(minutes / 60)) })}
	</p>
	<div class="mt-12 grid w-full max-w-3xl gap-4 sm:grid-cols-3">
		{@render fact(
			Calendar03Icon,
			t('recap.active_days'),
			num(days.length),
			days.length >= dayCount
				? t('recap.every_day')
				: t('recap.active_days_of', { count: num(dayCount) }),
			10,
			-2
		)}
		{@render fact(FireIcon, t('recap.longest_streak'), long('day', streak), undefined, 11, 1.5)}
		{#if big}
			{@render fact(
				MusicNote01Icon,
				t('recap.biggest_day'),
				fmt({ month: 'long', day: 'numeric' }).format(big.date),
				`${listened(big.secs, tag)}. ${t('recap.biggest_day_hint')}`,
				12,
				-1
			)}
		{/if}
	</div>
</div>
