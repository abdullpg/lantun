<script lang="ts">
	// The minutes, rolled up and set as big as the window takes, what they come to in days, and
	// three facts stuck on like notes.
	import { HugeiconsIcon, type IconSvgElement } from '@hugeicons/svelte';
	import { Calendar03Icon, FireIcon, MusicNote01Icon } from '@hugeicons/core-free-icons';
	import RecapOdometer from './RecapOdometer.svelte';
	import { t } from '$lib/i18n.svelte';
	import { motionMs } from '$lib/theme/theme.svelte';
	import { backToBack, biggestDay, longestRun } from '$lib/library/recap';
	import { listened } from '$lib/library/stats';
	import { getRecap } from './context';
	import { kicker } from './parts.svelte';
	import { fmt, long, num, tag as localeTag, unitWord } from './format';
	import { CENTER, POSTER } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	const tag = $derived(localeTag());
	const minutes = $derived(Math.round(stats.secs / 60));
	// A number of minutes is hard to picture; a number of days isn't. From two days up.
	const fullDays = $derived(Math.floor(stats.secs / 86400));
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

{#snippet fact(icon: IconSvgElement, label: string, value: string, detail: string | undefined, d: number, lean: string)}
	<div class={lean}>
		<div class="drop plate h-full rounded-3xl px-6 py-5 text-left" style="--d:{d}">
			<div class="flex items-center gap-2 text-sm opacity-65">
				<HugeiconsIcon {icon} class="size-4 text-(--pop)" />{label}
			</div>
			<div class="mt-2 text-3xl font-bold tracking-tight tabular-nums">{value}</div>
			{#if detail}<div class="mt-1 text-sm opacity-65">{detail}</div>{/if}
		</div>
	</div>
{/snippet}

<div class={CENTER}>
	{@render kicker(t('recap.time_lead'), 0)}
	<div class="pop relative mt-2 -rotate-5" style="--d:1">
		<p class="odometer text-[clamp(5rem,min(21vw,30vh),19rem)] font-bold leading-none tracking-[-0.06em]">
			<RecapOdometer value={minutes} {tag} run={rolled || still} />
		</p>
		<span class="slap pop-sticker absolute -bottom-5 -right-10 inline-block rotate-9 px-4 py-1.5 text-[clamp(1.25rem,2.6vw,2.25rem)]" style="--d:8">
			{unitWord('minute', minutes)}
		</span>
	</div>
	{#if fullDays >= 2}
		<p class="rise mt-6 {POSTER} origin-center!" style="--d:9;font-size:clamp(1.75rem,min(4.4vw,7vh),3.75rem)">
			{t('recap.time_days', { days: long('day', fullDays) })}
		</p>
	{/if}
	<p class="rise mt-3 max-w-2xl text-lg opacity-70" style="--d:10">
		{repeats >= 2 && topSong
			? t('recap.time_repeat', { song: topSong.song.title, count: num(repeats) })
			: t('recap.time_hours', { hours: long('hour', Math.round(minutes / 60)) })}
	</p>
	<div class="mt-6 grid w-full max-w-3xl gap-4 sm:grid-cols-3">
		{@render fact(
			Calendar03Icon,
			t('recap.active_days'),
			num(days.length),
			days.length >= dayCount
				? t('recap.every_day')
				: t('recap.active_days_of', { count: num(dayCount) }),
			11,
			'-rotate-3'
		)}
		{@render fact(FireIcon, t('recap.longest_streak'), long('day', streak), undefined, 12, 'translate-y-3 rotate-2')}
		{#if big}
			{@render fact(
				MusicNote01Icon,
				t('recap.biggest_day'),
				fmt({ month: 'long', day: 'numeric' }).format(big.date),
				`${listened(big.secs, tag)}. ${t('recap.biggest_day_hint')}`,
				13,
				'-rotate-1'
			)}
		{/if}
	</div>
</div>
