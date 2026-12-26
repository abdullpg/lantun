<script lang="ts">
	// When in the day the listening happens (a ring of its 24 hours), and what played then.
	import { t } from '$lib/i18n.svelte';
	import { thumb } from '$lib/library/thumb';
	import { byHour, persona } from '$lib/library/recap';
	import { busiest, listened } from '$lib/library/stats';
	import { kicker } from './parts.svelte';
	import { getRecap } from './context';
	import { fmt, hourName, percent, plays, tag } from './format';
	import { COL, POSTER, SPLIT } from './ui';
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

<div class={SPLIT}>
	<div class={COL}>
		{@render kicker(t('stats.when'))}
		<h2 class="slap mt-3 origin-left {POSTER}" style="--d:1;font-size:clamp(3rem,min(19cqi,15vh),8rem)">{t(`stats.persona.${who.part}`)}</h2>
		<p class="rise mt-2 text-xl opacity-70" style="--d:2">{t(`recap.persona_line.${who.part}`)}</p>
		<!-- The day as a ring, midnight at the top: the peak hour thick, and named in the middle. -->
		<div class="mt-8 flex items-center gap-6">
			<div class="pop relative size-[min(28vh,15rem,46cqi)] shrink-0" style="--d:4">
				<svg viewBox="0 0 100 100" class="size-full" fill="none" aria-hidden="true">
					{#each ARCS as d, h (h)}
						<path
							{d}
							stroke={h === peak ? 'var(--pop)' : 'currentColor'}
							stroke-width={h === peak ? 13 : 7}
							opacity={h === peak ? 1 : 0.14 + 0.5 * (clock[h] / clock[peak])}
						/>
					{/each}
				</svg>
				<div class="absolute inset-0 grid place-items-center">
					<span class="odometer text-[clamp(1.25rem,5cqi,2rem)] font-semibold tracking-tight">{hourName(peak)}</span>
				</div>
			</div>
			<ul class="sr-only" aria-label={t('recap.hours_title')}>
				{#each clock as secs, h (h)}
					{#if secs}<li>{hourName(h)}: {listened(secs, tag())}</li>{/if}
				{/each}
			</ul>
			<div class="rise flex min-w-0 flex-col gap-2" style="--d:5">
				<p class="text-sm opacity-65">{t('recap.peak_hour')}</p>
				<p class="leading-snug">{t(`recap.share_line.${who.part}`, { percent: percent(who.share) })}</p>
				<!-- With two weeks of days the week has a slide of its own. -->
				{#if weekday && stats.days.length < 14}
					<p class="leading-snug">
						{t('recap.weekday_line', { day: fmt({ weekday: 'long' }).format(new Date(2026, 0, 4 + weekday.day)) })}
					</p>
				{/if}
			</div>
		</div>
	</div>
	{#if r.data.partSongs.length}
		<div class={COL}>
			<p class="rise text-sm opacity-65" style="--d:3">{t(`recap.part_songs.${who.part}`)}</p>
			<ol class="rise plate mt-4 rotate-2 divide-y divide-white/8 rounded-3xl px-5 py-2" style="--d:4">
				{#each r.data.partSongs as s, i (s.song.video_id)}
					<li class="slide-in flex items-center gap-4 py-3" style="--d:{5 + i}">
						<img
							src={thumb(s.song.thumbnail, 200)}
							alt=""
							draggable="false"
							class="size-[clamp(3rem,8vh,4.5rem)] shrink-0 rounded-xl object-cover"
						/>
						<div class="min-w-0 flex-1">
							<div class="truncate text-lg font-semibold">{s.song.title}</div>
							<div class="truncate text-sm opacity-65">{s.song.artists}</div>
						</div>
						<span class="shrink-0 text-sm tabular-nums opacity-65">{plays(s.plays)}</span>
					</li>
				{/each}
			</ol>
		</div>
	{/if}
</div>
