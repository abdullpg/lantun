<script lang="ts">
	// When in the day the listening happens (a ring of its 24 hours), and what played then.
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/thumb';
	import { byHour, persona } from '$lib/recap';
	import { busiest, listened } from '$lib/stats';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, hourName, percent, plays, tag } from './format';
	import { COL, H2 } from './ui';
	import type { SlideProps } from './types';

	let { stats }: SlideProps = $props();
	const r = getRecap();
	// Only shown with something in `hours` (slides.ts).
	const who = $derived(persona(stats.hours)!);
	const weekday = $derived(busiest(stats.hours));
	const clock = $derived(byHour(stats.hours));
	const peak = $derived(clock.indexOf(Math.max(...clock)));
	// One arc per hour, midnight at the top, a small gap between them.
	const at = (deg: number) => {
		const a = ((deg - 90) * Math.PI) / 180;
		return `${(50 + 42 * Math.cos(a)).toFixed(2)} ${(50 + 42 * Math.sin(a)).toFixed(2)}`;
	};
	const ARCS = Array.from({ length: 24 }, (_, h) => `M${at(h * 15 + 1.5)}A42 42 0 0 1 ${at(h * 15 + 13.5)}`);
</script>

<div
	class="relative m-auto grid w-full max-w-7xl items-center gap-16 px-24 py-20 md:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]"
>
	<div class={COL}>
		{@render kicker(t('stats.when'))}
		<h2 class="rise mt-5 {H2}" style="--d:1;font-size:clamp(3rem,15cqi,8rem)">
			{t(`stats.persona.${who.part}`)}
		</h2>
		<p class="rise mt-3 text-[clamp(1.25rem,4.5cqi,2rem)] font-extrabold leading-snug" style="--d:2">
			{t(`recap.persona_line.${who.part}`)}
		</p>
		<!-- The day as a ring, midnight at the top: the peak hour thick, and named in the middle. -->
		<div class="mt-8 flex items-center gap-6">
			<div class="pop relative size-[min(28vh,15rem,46cqi)] shrink-0" style="--d:4">
				<svg viewBox="0 0 100 100" class="size-full" fill="none" aria-hidden="true">
					{#each ARCS as d, h (h)}
						<path
							{d}
							stroke={h === peak ? 'var(--pop)' : 'currentColor'}
							stroke-width={h === peak ? 15 : 8}
							opacity={h === peak ? 1 : 0.18 + 0.62 * (clock[h] / clock[peak])}
						/>
					{/each}
				</svg>
				<div class="absolute inset-0 grid place-items-center">
					<span class="odometer text-[clamp(1.25rem,5cqi,2.25rem)] font-bold tracking-tight">{hourName(peak)}</span>
				</div>
			</div>
			<ul class="sr-only" aria-label={t('recap.hours_title')}>
				{#each clock as secs, h (h)}
					{#if secs}<li>{hourName(h)}: {listened(secs, tag())}</li>{/if}
				{/each}
			</ul>
			<div class="rise flex min-w-0 flex-col gap-2" style="--d:5">
				<p class="text-xs font-extrabold uppercase tracking-[0.18em] opacity-70">{t('recap.peak_hour')}</p>
				<p class="text-lg font-semibold leading-snug opacity-85">
					{t(`recap.share_line.${who.part}`, { percent: percent(who.share) })}
				</p>
				<!-- With two weeks of days the week has a slide of its own. -->
				{#if weekday && stats.days.length < 14}
					<p class="text-lg font-semibold leading-snug opacity-85">
						{t('recap.weekday_line', {
							day: fmt({ weekday: 'long' }).format(new Date(2026, 0, 4 + weekday.day))
						})}
					</p>
				{/if}
			</div>
		</div>
	</div>
	{#if r.data.partSongs.length}
		<div class={COL}>
			<p class="rise text-xs font-extrabold uppercase tracking-[0.18em] opacity-70" style="--d:3">
				{t(`recap.part_songs.${who.part}`)}
			</p>
			<ol class="mt-5 flex flex-col gap-4">
				{#each r.data.partSongs as s, i (s.song.video_id)}
					<li class="slide-in flex items-center gap-4" style="--d:{5 + i}">
						<img
							src={thumb(s.song.thumbnail, 200)}
							alt=""
							draggable="false"
							class="size-[clamp(3.5rem,10vh,6rem)] shrink-0 rounded-xl object-cover shadow-[0_12px_30px_-10px_rgb(0_0_0/0.6)]"
						/>
						<div class="min-w-0 flex-1">
							<div class="truncate text-xl font-extrabold">{s.song.title}</div>
							<div class="truncate font-medium opacity-75">{s.song.artists}</div>
						</div>
						<span class="shrink-0 text-sm font-bold tabular-nums opacity-75">{plays(s.plays)}</span>
					</li>
				{/each}
			</ol>
		</div>
	{/if}
</div>
